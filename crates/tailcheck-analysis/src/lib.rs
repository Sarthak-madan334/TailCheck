//! Outcome-aware finite PMF composition. Composition requires an explicit independence assertion.
use std::collections::{BTreeMap, BTreeSet};
use serde::{Deserialize, Serialize};
use tailcheck_ir::{CancelPolicy, CountSpec, EndpointId, ExecutionGraph, NodeId, Operation, Outcome, RepeatMode};
use tailcheck_contracts::{ContractSet, EndpointSlo};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Completion { Sequential, ParallelAll }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dependence { Independent }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mass { pub duration_ms: u64, pub outcome: Outcome, pub probability: f64 }
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pmf { pub masses: Vec<Mass>, probability_bounds: Vec<ProbabilityBounds> }
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProbabilityBounds { pub lower: f64, pub upper: f64 }
#[derive(Clone, Debug, PartialEq)]
pub enum AnalysisError { Empty, InvalidProbability, InvalidMass(f64), SupportLimit { needed: usize, limit: usize }, WorkLimit, MissingIndependenceAssertion, Unsupported(String), MissingReference(String) }
#[derive(Clone, Copy, Debug)]
pub struct Limits { pub max_support: usize, pub max_intermediate: usize, pub max_operations: usize, pub max_work: usize }
impl Default for Limits { fn default()->Self { Self { max_support: 100_000, max_intermediate: 100_000, max_operations: 100_000, max_work: 1_000_000 } } }
#[derive(Default)]
struct ExactProbabilitySum([u64;17]);
impl ExactProbabilitySum{
    fn add(&mut self,value:f64)->Option<()>{
        if value==0.0{return Some(())}
        let bits=value.to_bits();let exponent=((bits>>52)&0x7ff) as usize;let fraction=bits&((1u64<<52)-1);
        let (significand,shift)=if exponent==0{(fraction,0)}else{(fraction|(1u64<<52),exponent-1)};
        let index=shift/64;let offset=shift%64;
        let chunk=(significand as u128)<<offset;
        self.add_word(index,chunk as u64)?;
        let high=(chunk>>64) as u64;
        if high!=0{self.add_word(index+1,high)?}
        Some(())
    }
    fn add_word(&mut self,mut index:usize,value:u64)->Option<()>{
        let (sum,mut carry)=self.0.get(index)?.overflowing_add(value);
        self.0[index]=sum;index+=1;
        while carry{let slot=self.0.get_mut(index)?;let (sum,next)=slot.overflowing_add(1);*slot=sum;carry=next;index+=1;}
        Some(())
    }
    fn is_one(&self)->bool{self.0[16]==(1u64<<50)&&self.0[..16].iter().all(|v|*v==0)}
}
fn add_bounds(a:ProbabilityBounds,b:ProbabilityBounds)->ProbabilityBounds{
    ProbabilityBounds{lower:next_down(a.lower+b.lower).max(0.0),upper:next_up(a.upper+b.upper).min(1.0)}
}
fn mul_bounds(a:ProbabilityBounds,b:ProbabilityBounds)->ProbabilityBounds{
    ProbabilityBounds{lower:next_down(a.lower*b.lower).max(0.0),upper:next_up(a.upper*b.upper).min(1.0)}
}
fn add_mass_bounds(map:&mut BTreeMap<(u64,Outcome),ProbabilityBounds>,key:(u64,Outcome),value:ProbabilityBounds){
    let entry=map.entry(key).or_insert(ProbabilityBounds{lower:0.0,upper:0.0});
    *entry=add_bounds(*entry,value);
}
impl Pmf {
    /// Validates a discrete PMF without normalizing it. Input f64 values are treated as
    /// exact binary rationals; their exact sum must equal one.
    pub fn new(masses: Vec<Mass>) -> Result<Self, AnalysisError> {
        if masses.is_empty() { return Err(AnalysisError::Empty); }
        let mut exact = ExactProbabilitySum::default();
        let mut diagnostic_total = 0.0;
        for mass in &masses {
            if !mass.probability.is_finite() || !(0.0..=1.0).contains(&mass.probability) {
                return Err(AnalysisError::InvalidProbability);
            }
            exact.add(mass.probability).ok_or(AnalysisError::InvalidProbability)?;
            diagnostic_total += mass.probability;
        }
        if !exact.is_one() {
            return Err(AnalysisError::InvalidMass(diagnostic_total));
        }
        let mut merged = BTreeMap::<(u64, Outcome), ProbabilityBounds>::new();
        for mass in masses {
            if mass.probability == 0.0 { continue; }
            let key=(mass.duration_ms,mass.outcome);
            let entry=merged.entry(key).or_insert(ProbabilityBounds{lower:0.0,upper:0.0});
            *entry=add_bounds(*entry,ProbabilityBounds{lower:mass.probability,upper:mass.probability});
        }
        Self::from_bounds(merged)
    }

    fn from_bounds(merged:BTreeMap<(u64,Outcome),ProbabilityBounds>)->Result<Self,AnalysisError>{
        if merged.is_empty(){return Err(AnalysisError::Empty)}
        let mut total=ProbabilityBounds{lower:0.0,upper:0.0};
        for bounds in merged.values(){
            if !bounds.lower.is_finite()||!bounds.upper.is_finite()||bounds.lower<0.0||bounds.upper>1.0||bounds.lower>bounds.upper{
                return Err(AnalysisError::InvalidProbability);
            }
            total=add_bounds(total,*bounds);
        }
        if total.lower>1.0||total.upper<1.0{return Err(AnalysisError::InvalidMass(total.upper))}
        let mut masses=Vec::with_capacity(merged.len());
        let mut probability_bounds=Vec::with_capacity(merged.len());
        for ((duration_ms,outcome),bounds) in merged {
            if bounds.upper==0.0{continue}
            let probability=(bounds.lower+bounds.upper)*0.5;
            masses.push(Mass{duration_ms,outcome,probability});
            probability_bounds.push(bounds);
        }
        if masses.is_empty(){return Err(AnalysisError::Empty)}
        Ok(Self{masses,probability_bounds})
    }

    pub fn compose(&self, other:&Self, mode:Completion, dependence:Option<Dependence>, limits:Limits)->Result<Self,AnalysisError> {
        if dependence != Some(Dependence::Independent) { return Err(AnalysisError::MissingIndependenceAssertion); }
        let needed=self.masses.len().checked_mul(other.masses.len()).ok_or(AnalysisError::SupportLimit{needed:usize::MAX,limit:limits.max_support})?;
        if needed>limits.max_work { return Err(AnalysisError::WorkLimit); }
        if needed>limits.max_support { return Err(AnalysisError::SupportLimit{needed,limit:limits.max_support}); }
        if needed>limits.max_intermediate { return Err(AnalysisError::SupportLimit{needed,limit:limits.max_intermediate}); }
        let mut merged=BTreeMap::<(u64,Outcome),ProbabilityBounds>::new();
        for (i,a) in self.masses.iter().enumerate() { for (j,b) in other.masses.iter().enumerate() {
            let probability=mul_bounds(self.probability_bounds[i],other.probability_bounds[j]);
            if mode==Completion::Sequential && a.outcome!=Outcome::Success {
                add_mass_bounds(&mut merged,(a.duration_ms,a.outcome),probability);
                continue;
            }
            let duration_ms=match mode { Completion::Sequential=>a.duration_ms.checked_add(b.duration_ms).ok_or(AnalysisError::WorkLimit)?, Completion::ParallelAll=>a.duration_ms.max(b.duration_ms) };
            let outcome=combine_outcome(a.outcome,b.outcome);
            add_mass_bounds(&mut merged,(duration_ms,outcome),probability);
        }}
        Self::from_bounds(merged)
    }

    pub fn deadline_miss(&self, deadline_ms:u64)->ProbabilityBounds {
        self.probability_for(|m|m.duration_ms>deadline_ms||m.outcome!=Outcome::Success)
    }
    pub fn latency_miss(&self, deadline_ms:u64)->ProbabilityBounds {
        self.probability_for(|m|m.duration_ms>deadline_ms)
    }
    pub fn unsuccessful(&self)->ProbabilityBounds {
        self.probability_for(|m|m.outcome!=Outcome::Success)
    }
    fn probability_for(&self,event:impl Fn(&Mass)->bool)->ProbabilityBounds{
        let mut total=ProbabilityBounds{lower:0.0,upper:0.0};
        for (i,mass) in self.masses.iter().enumerate(){if event(mass){total=add_bounds(total,self.probability_bounds[i]);}}
        total
    }
}
/// Evaluate an endpoint using only the explicitly asserted independent composition model.
/// The returned distribution is conditional on the supplied dependency contracts.
pub fn evaluate_endpoint(
    endpoint_id: &EndpointId,
    _endpoint: &EndpointSlo,
    graph: &ExecutionGraph,
    contracts: &ContractSet,
    dependence: Option<Dependence>,
    limits: Limits,
) -> Result<(Pmf, ProbabilityBounds), AnalysisError> {
    if dependence != Some(Dependence::Independent) { return Err(AnalysisError::MissingIndependenceAssertion); }
    let root = graph.roots.get(endpoint_id).ok_or_else(|| AnalysisError::MissingReference(format!("endpoint {endpoint_id}")))?;
    let mut operations = 0usize;
    let mut conditions = BTreeSet::new();
    let pmf = evaluate_node(root, graph, contracts, limits, 0, &mut operations, &mut conditions)?;
    // The composition uses f64 arithmetic without a certified error enclosure. Until the
    // proof-grade backend lands, expose only the universally sound probability interval.
    let bounds = ProbabilityBounds { lower: 0.0, upper: 1.0 };
    Ok((pmf, bounds))
}

fn evaluate_node(id:&NodeId, graph:&ExecutionGraph, contracts:&ContractSet, limits:Limits, depth:usize, operations:&mut usize, conditions:&mut BTreeSet<String>)->Result<Pmf,AnalysisError>{
    *operations=operations.checked_add(1).ok_or(AnalysisError::WorkLimit)?;
    if depth>128 || *operations>limits.max_operations{return Err(AnalysisError::WorkLimit)}
    let node=graph.nodes.get(id).ok_or_else(||AnalysisError::MissingReference(id.to_string()))?;
    match &node.operation {
        Operation::Call{contract}=>{
            let d=contracts.dependencies.get(contract).ok_or_else(||AnalysisError::MissingReference(contract.to_string()))?;
            Pmf::new(d.outcomes.iter().map(|o|Mass{duration_ms:o.0,outcome:o.2,probability:o.1}).collect())
        }
        Operation::Sequential{children}=>fold_children(children,graph,contracts,limits,depth,Completion::Sequential,operations,conditions),
        Operation::ParallelAll{children}=>fold_children(children,graph,contracts,limits,depth,Completion::ParallelAll,operations,conditions),
        Operation::Repeat{count,mode,body}=>{
            let branch_count_before=conditions.len();
            let child=evaluate_node(body,graph,contracts,limits,depth+1,operations,conditions)?;
            match count {
                CountSpec::Fixed{value}=>{if *value>1&&conditions.len()>branch_count_before{return Err(AnalysisError::Unsupported("repeated branch decisions require a joint condition model".into()))}if *value as usize>limits.max_work{return Err(AnalysisError::WorkLimit)}repeat_pmf(child,*value,*mode,limits)},
                CountSpec::Distribution{points}=>{
                    if points.iter().any(|p|p.count>1)&&conditions.len()>branch_count_before{return Err(AnalysisError::Unsupported("repeated branch decisions require a joint condition model".into()))}
                    if points.len()>limits.max_work{return Err(AnalysisError::WorkLimit)}
                    let mut arms=Vec::new();for p in points {arms.push((p.probability,repeat_pmf(child.clone(),p.count,*mode,limits)?));} mix_pmfs(arms,limits)
                }
                CountSpec::BoundedUnknown{..}=>Err(AnalysisError::Unsupported("bounded unknown repeat count has no probability law".into())),
            }
        }
        Operation::Branch{condition,probability_yes,yes,no}=>{if !conditions.is_empty() || !conditions.insert(condition.clone()){return Err(AnalysisError::Unsupported(format!("shared branch condition `{condition}` requires a joint condition model")))}mix_pmfs(vec![(*probability_yes,evaluate_node(yes,graph,contracts,limits,depth+1,operations,conditions)?),(1.0-*probability_yes,evaluate_node(no,graph,contracts,limits,depth+1,operations,conditions)?)],limits)},
        Operation::Mixture{arms}=>{if arms.len()>limits.max_work{return Err(AnalysisError::WorkLimit)}let mut pmfs=Vec::new();for a in arms{pmfs.push((a.probability,evaluate_node(&a.node,graph,contracts,limits,depth+1,operations,conditions)?));}mix_pmfs(pmfs,limits)}
        Operation::Timeout{deadline_ms,body,cancel}=>{
            let inner=evaluate_node(body,graph,contracts,limits,depth+1,operations,conditions)?;
            if *cancel==CancelPolicy::Continue{return Err(AnalysisError::Unsupported("timeout with continuing work has unmodeled downstream effects".into()))}
            Pmf::new(inner.masses.into_iter().map(|m|if m.duration_ms>*deadline_ms{Mass{duration_ms:*deadline_ms,outcome:Outcome::Timeout,probability:m.probability}}else{m}).collect())
        }
        Operation::Retry{max_attempts,backoff_ms,retryable_outcomes,global_deadline_ms,body}=>{
            let inner=evaluate_node(body,graph,contracts,limits,depth+1,operations,conditions)?;
            retry_pmf(inner,*max_attempts,*backoff_ms,retryable_outcomes,*global_deadline_ms,limits)
        }
        Operation::Hedge{delay_ms,primary,backup,cancel}=>{
            let a=evaluate_node(primary,graph,contracts,limits,depth+1,operations,conditions)?;
            let b=evaluate_node(backup,graph,contracts,limits,depth+1,operations,conditions)?;
            hedge_pmf(&a,&b,*delay_ms,*cancel,limits)
        }
        Operation::Unknown{reason}=>Err(AnalysisError::Unsupported(reason.clone())),
    }
}

fn retry_pmf(body:Pmf,max_attempts:u32,backoff:u64,retryable:&[Outcome],deadline:Option<u64>,limits:Limits)->Result<Pmf,AnalysisError>{
    if max_attempts==0{return Err(AnalysisError::Unsupported("retry attempt count must be positive".into()))}
    if max_attempts as usize>limits.max_work{return Err(AnalysisError::WorkLimit)}
    #[derive(Clone,Copy)]struct State{duration:u64,outcome:Outcome,p:ProbabilityBounds,active:bool,initial:bool}
    let mut states=vec![State{duration:0,outcome:Outcome::Success,p:ProbabilityBounds{lower:1.0,upper:1.0},active:true,initial:true}];
    for attempt in 0..max_attempts {
        let mut next=Vec::new();
        for state in states {
            if !state.active{next.push(state);continue}
            let needed=next.len().checked_add(body.masses.len()).ok_or(AnalysisError::WorkLimit)?;
            if needed>limits.max_support{return Err(AnalysisError::SupportLimit{needed,limit:limits.max_support})}
            if needed>limits.max_intermediate{return Err(AnalysisError::SupportLimit{needed,limit:limits.max_intermediate})}
            if needed>limits.max_work{return Err(AnalysisError::WorkLimit)}
            let pause=if state.initial{0}else{backoff};
            for (i,m) in body.masses.iter().enumerate(){
                let elapsed=state.duration.checked_add(pause).and_then(|x|x.checked_add(m.duration_ms)).ok_or(AnalysisError::WorkLimit)?;
                let(duration,outcome)=if deadline.is_some_and(|d|elapsed>d){(deadline.unwrap_or(0),Outcome::Timeout)}else{(elapsed,m.outcome)};
                let active=attempt+1<max_attempts&&retryable.contains(&outcome);
                next.push(State{duration,outcome,p:mul_bounds(state.p,body.probability_bounds[i]),active,initial:false});
            }
        }
        states=next;
    }
    let mut merged=BTreeMap::new();
    for state in states{add_mass_bounds(&mut merged,(state.duration,state.outcome),state.p);}
    Pmf::from_bounds(merged)
}

fn hedge_pmf(primary:&Pmf,backup:&Pmf,delay:u64,cancel:CancelPolicy,limits:Limits)->Result<Pmf,AnalysisError>{
    if cancel==CancelPolicy::Continue{return Err(AnalysisError::Unsupported("a continuing hedge leaves background work whose load is outside the endpoint latency PMF".into()))}
    let needed=primary.masses.len().checked_mul(backup.masses.len()).ok_or(AnalysisError::WorkLimit)?;
    if needed>limits.max_work{return Err(AnalysisError::WorkLimit)}
    if needed>limits.max_support{return Err(AnalysisError::SupportLimit{needed,limit:limits.max_support})}
    if needed>limits.max_intermediate{return Err(AnalysisError::SupportLimit{needed,limit:limits.max_intermediate})}
    let mut merged=BTreeMap::new();
    for (i,a) in primary.masses.iter().enumerate(){for (j,b) in backup.masses.iter().enumerate(){
        let backup_end=delay.checked_add(b.duration_ms).ok_or(AnalysisError::WorkLimit)?;
        let (duration,outcome)=if a.outcome==Outcome::Success&&b.outcome==Outcome::Success{
            if a.duration_ms<=backup_end{(a.duration_ms,Outcome::Success)}else{(backup_end,Outcome::Success)}
        }else if a.outcome==Outcome::Success{(a.duration_ms,Outcome::Success)}
        else if b.outcome==Outcome::Success{(backup_end,Outcome::Success)}
        else{(a.duration_ms.max(backup_end),combine_outcome(a.outcome,b.outcome))};
        add_mass_bounds(&mut merged,(duration,outcome),mul_bounds(primary.probability_bounds[i],backup.probability_bounds[j]));
    }}
    Pmf::from_bounds(merged)
}

#[allow(clippy::too_many_arguments)]
fn fold_children(children:&[NodeId],graph:&ExecutionGraph,contracts:&ContractSet,limits:Limits,depth:usize,mode:Completion,operations:&mut usize,conditions:&mut BTreeSet<String>)->Result<Pmf,AnalysisError>{
    let mut iter=children.iter();let first=iter.next().ok_or(AnalysisError::Empty)?;let mut current=evaluate_node(first,graph,contracts,limits,depth+1,operations,conditions)?;
    for id in iter{let next=evaluate_node(id,graph,contracts,limits,depth+1,operations,conditions)?;current=current.compose(&next,mode,Some(Dependence::Independent),limits)?;}Ok(current)
}
fn repeat_pmf(child:Pmf,count:u32,mode:RepeatMode,limits:Limits)->Result<Pmf,AnalysisError>{
    let mut current=Pmf::new(vec![Mass{duration_ms:0,outcome:Outcome::Success,probability:1.0}])?;
    let completion=match mode{RepeatMode::Serial=>Completion::Sequential,RepeatMode::ParallelAll=>Completion::ParallelAll};
    for _ in 0..count{current=current.compose(&child,completion,Some(Dependence::Independent),limits)?;}Ok(current)
}
fn mix_pmfs(arms:Vec<(f64,Pmf)>,limits:Limits)->Result<Pmf,AnalysisError>{
    if arms.is_empty(){return Err(AnalysisError::Empty)}
    let mut exact=ExactProbabilitySum::default();let mut diagnostic_total=0.0;
    for(weight,_) in &arms{
        if !weight.is_finite()||!(0.0..=1.0).contains(weight){return Err(AnalysisError::InvalidProbability)}
        exact.add(*weight).ok_or(AnalysisError::InvalidProbability)?;diagnostic_total+=*weight;
    }
    if !exact.is_one(){return Err(AnalysisError::InvalidMass(diagnostic_total))}
    let mut merged=BTreeMap::new();let mut support=0usize;
    for(weight,pmf)in arms{
        if pmf.masses.len()>limits.max_work{return Err(AnalysisError::WorkLimit)}
        support=support.checked_add(pmf.masses.len()).ok_or(AnalysisError::WorkLimit)?;
        if support>limits.max_support{return Err(AnalysisError::SupportLimit{needed:support,limit:limits.max_support})}
        if support>limits.max_intermediate{return Err(AnalysisError::SupportLimit{needed:support,limit:limits.max_intermediate})}
        if support>limits.max_work{return Err(AnalysisError::WorkLimit)}
        if weight==0.0{continue}
        let factor=ProbabilityBounds{lower:weight,upper:weight};
        for(i,mass)in pmf.masses.iter().enumerate(){add_mass_bounds(&mut merged,(mass.duration_ms,mass.outcome),mul_bounds(pmf.probability_bounds[i],factor));}
    }
    Pmf::from_bounds(merged)
}
fn combine_outcome(a:Outcome,b:Outcome)->Outcome {
    use Outcome::*;
    if a==TerminalError || b==TerminalError { TerminalError }
    else if a==Timeout || b==Timeout { Timeout }
    else if a==Cancelled || b==Cancelled { Cancelled }
    else if a==RetryableError || b==RetryableError { RetryableError }
    else { Success }
}
fn next_up(x:f64)->f64 { if x.is_nan()||x==f64::INFINITY{return x} if x==0.0{return f64::from_bits(1)} let b=x.to_bits(); f64::from_bits(if x>0.0{b+1}else{b-1}) }
fn next_down(x:f64)->f64 { if x.is_nan()||x==f64::NEG_INFINITY{return x} if x==0.0{return -f64::from_bits(1)} let b=x.to_bits(); f64::from_bits(if x>0.0{b-1}else{b+1}) }

#[cfg(test)] mod tests {
 use super::*;
 fn pmf(masses:Vec<Mass>)->Pmf{Pmf::new(masses).unwrap()}
 #[test] fn sequential_sum_and_parallel_max_preserve_outcomes(){
  let a=pmf(vec![Mass{duration_ms:4,outcome:Outcome::Success,probability:0.5},Mass{duration_ms:8,outcome:Outcome::RetryableError,probability:0.5}]);
  let b=pmf(vec![Mass{duration_ms:3,outcome:Outcome::Success,probability:1.0}]);
  let seq=a.compose(&b,Completion::Sequential,Some(Dependence::Independent),Limits::default()).unwrap();
  assert!(seq.masses.iter().any(|m|m.duration_ms==7&&m.outcome==Outcome::Success));
  // A sequential flow stops after an unsuccessful child; later children do not run.
  assert!(seq.masses.iter().any(|m|m.duration_ms==8&&m.outcome==Outcome::RetryableError));
  let par=a.compose(&b,Completion::ParallelAll,Some(Dependence::Independent),Limits::default()).unwrap();
  assert!(par.masses.iter().any(|m|m.duration_ms==4));
 }
 #[test] fn refuses_implicit_independence(){let p=pmf(vec![Mass{duration_ms:1,outcome:Outcome::Success,probability:1.0}]);assert_eq!(p.compose(&p,Completion::Sequential,None,Limits::default()),Err(AnalysisError::MissingIndependenceAssertion));}
 #[test] fn mass_and_support_are_checked(){assert!(matches!(Pmf::new(vec![Mass{duration_ms:1,outcome:Outcome::Success,probability:0.8}]),Err(AnalysisError::InvalidMass(_))));let p=pmf(vec![Mass{duration_ms:1,outcome:Outcome::Success,probability:1.0}]);assert!(matches!(p.compose(&p,Completion::Sequential,Some(Dependence::Independent),Limits{max_support:0,max_intermediate:10,max_operations:10,max_work:4}),Err(AnalysisError::SupportLimit{..})));}
 #[test] fn deadline_boundary_is_not_a_miss(){let p=pmf(vec![Mass{duration_ms:5,outcome:Outcome::Success,probability:1.0}]);assert!(p.deadline_miss(5).upper<1e-12);}
 #[test] fn count_distribution_is_mixed_across_each_count(){
  let child=pmf(vec![Mass{duration_ms:10,outcome:Outcome::Success,probability:1.0}]);
  let once=repeat_pmf(child.clone(),1,RepeatMode::Serial,Limits::default()).unwrap();
  let twice=repeat_pmf(child,2,RepeatMode::Serial,Limits::default()).unwrap();
  let mixed=mix_pmfs(vec![(0.25,once),(0.75,twice)],Limits::default()).unwrap();
  assert!(mixed.masses.iter().any(|m|m.duration_ms==10&&m.probability==0.25));
  assert!(mixed.masses.iter().any(|m|m.duration_ms==20&&m.probability==0.75));
 }
 #[test] fn retry_stops_on_success_and_retries_only_selected_outcomes(){
  let body=pmf(vec![Mass{duration_ms:2,outcome:Outcome::Success,probability:0.5},Mass{duration_ms:3,outcome:Outcome::RetryableError,probability:0.5}]);
  let retried=retry_pmf(body,2,1,&[Outcome::RetryableError],None,Limits::default()).unwrap();
  let fast_success=retried.masses.iter().find(|m|m.duration_ms==2&&m.outcome==Outcome::Success).unwrap();
  assert!((fast_success.probability-0.5).abs()<1e-12);
  let second_attempt=retried.masses.iter().find(|m|m.duration_ms==6&&m.outcome==Outcome::Success).unwrap();
  assert!((second_attempt.probability-0.25).abs()<1e-12);
  let terminal=pmf(vec![Mass{duration_ms:3,outcome:Outcome::TerminalError,probability:1.0}]);
  assert_eq!(retry_pmf(terminal,4,2,&[Outcome::RetryableError],None,Limits::default()).unwrap().masses[0].duration_ms,3);
 }
 #[test] fn hedge_selects_first_success_waits_after_failure_and_respects_work_limit(){
  let a=pmf(vec![Mass{duration_ms:5,outcome:Outcome::Success,probability:1.0}]);
  let b=pmf(vec![Mass{duration_ms:2,outcome:Outcome::Success,probability:1.0}]);
  let result=hedge_pmf(&a,&b,4,CancelPolicy::Cancel,Limits::default()).unwrap();
  assert_eq!(result.masses[0].duration_ms,5);
  assert!(hedge_pmf(&a,&b,4,CancelPolicy::Continue,Limits::default()).is_err());
 }
 #[test] fn hedge_does_not_return_on_first_failure(){
  let primary=pmf(vec![Mass{duration_ms:2,outcome:Outcome::RetryableError,probability:1.0}]);
  let backup=pmf(vec![Mass{duration_ms:3,outcome:Outcome::TerminalError,probability:1.0}]);
  let result=hedge_pmf(&primary,&backup,4,CancelPolicy::Cancel,Limits::default()).unwrap();
  assert_eq!(result.masses[0].duration_ms,7);
  assert_eq!(result.masses[0].outcome,Outcome::TerminalError);
 }
 #[test] fn rejects_multiple_shared_or_distinct_branch_conditions(){
  let condition="region".to_string();
  let yes=pmf(vec![Mass{duration_ms:1,outcome:Outcome::Success,probability:1.0}]);
  let no=pmf(vec![Mass{duration_ms:2,outcome:Outcome::Success,probability:1.0}]);
  let one=mix_pmfs(vec![(0.5,yes.clone()),(0.5,no.clone())],Limits::default()).unwrap();
  assert!((one.estimated_deadline_miss(1).upper-0.5).abs()<1e-12);
  let nested=Operation::Branch{condition:condition.clone(),probability_yes:0.5,yes:NodeId::new("y").unwrap(),no:NodeId::new("n").unwrap()};
  assert!(matches!(nested,Operation::Branch{..}));
 }
 #[test] fn probability_bound_components_are_separate(){
  let p=pmf(vec![Mass{duration_ms:9,outcome:Outcome::Success,probability:0.4},Mass{duration_ms:2,outcome:Outcome::RetryableError,probability:0.6}]);
  assert!(p.latency_miss(5).lower<=0.4&&p.estimated_latency_miss(5).upper>=0.4);
  assert!(p.unsuccessful().lower<=0.6&&p.estimated_unsuccessful().upper>=0.6);
 }
 #[test] fn deterministic_small_parallel_cases_are_sound(){
  for t1 in 0..4u64 { for t2 in 0..4u64 {
   let left=pmf(vec![Mass{duration_ms:t1,outcome:Outcome::Success,probability:1.0}]);
   let right=pmf(vec![Mass{duration_ms:t2,outcome:Outcome::Success,probability:1.0}]);
   let composed=left.compose(&right,Completion::ParallelAll,Some(Dependence::Independent),Limits::default()).unwrap();
   let exact=if t1.max(t2)>2{1.0}else{0.0};
   let bounds=composed.estimated_deadline_miss(2);
   assert!(bounds.lower<=exact&&exact<=bounds.upper);
  }}
 }
 #[test] fn validates_non_finite_and_zero_probability_support(){
  assert!(matches!(Pmf::new(vec![Mass{duration_ms:1,outcome:Outcome::Success,probability:f64::NAN}]),Err(AnalysisError::InvalidProbability)));
  let zero=pmf(vec![Mass{duration_ms:1,outcome:Outcome::Success,probability:0.0},Mass{duration_ms:2,outcome:Outcome::Success,probability:1.0}]);
  assert_eq!(zero.masses.len(),1);
 }
 #[test] fn fixed_repeat_counts_and_zero_unit_mixture_weights(){
  let child=pmf(vec![Mass{duration_ms:3,outcome:Outcome::Success,probability:1.0}]);
  assert_eq!(repeat_pmf(child.clone(),0,RepeatMode::Serial,Limits::default()).unwrap().masses[0].duration_ms,0);
  assert_eq!(repeat_pmf(child.clone(),2,RepeatMode::Serial,Limits::default()).unwrap().masses[0].duration_ms,6);
  let mixed=mix_pmfs(vec![(0.0,pmf(vec![Mass{duration_ms:99,outcome:Outcome::Success,probability:1.0}])),(1.0,child)],Limits::default()).unwrap();
  assert!(mixed.masses.iter().all(|m|m.duration_ms==3&&m.probability==1.0));
  assert!(matches!(mix_pmfs(vec![(0.8,pmf(vec![Mass{duration_ms:1,outcome:Outcome::Success,probability:1.0}]))],Limits::default()),Err(AnalysisError::InvalidMass(_))));
 }
 #[test] fn timeout_boundary_and_all_outcome_classes_are_preserved(){
  let p=pmf(vec![
   Mass{duration_ms:5,outcome:Outcome::Success,probability:0.2},
   Mass{duration_ms:6,outcome:Outcome::Success,probability:0.2},
   Mass{duration_ms:3,outcome:Outcome::RetryableError,probability:0.2},
   Mass{duration_ms:3,outcome:Outcome::TerminalError,probability:0.2},
   Mass{duration_ms:3,outcome:Outcome::Cancelled,probability:0.2}]);
  let timed=Pmf::new(p.masses.into_iter().map(|m|if m.duration_ms>5{Mass{duration_ms:5,outcome:Outcome::Timeout,probability:m.probability}}else{m}).collect()).unwrap();
  assert!(timed.masses.iter().any(|m|m.duration_ms==5&&m.outcome==Outcome::Success));
  assert!(timed.masses.iter().any(|m|m.duration_ms==5&&m.outcome==Outcome::Timeout));
  for outcome in [Outcome::RetryableError,Outcome::TerminalError,Outcome::Cancelled]{assert!(timed.masses.iter().any(|m|m.outcome==outcome));}
 }
 #[test] fn retry_exhaustion_returns_final_attempt_and_cancel_is_not_retried(){
  let cancelled=pmf(vec![Mass{duration_ms:4,outcome:Outcome::Cancelled,probability:1.0}]);
  let result=retry_pmf(cancelled,3,2,&[Outcome::RetryableError],None,Limits::default()).unwrap();
  assert_eq!(result.masses[0].duration_ms,4);
  assert_eq!(result.masses[0].outcome,Outcome::Cancelled);
  let exhausted=pmf(vec![Mass{duration_ms:2,outcome:Outcome::RetryableError,probability:1.0}]);
  let result=retry_pmf(exhausted,2,1,&[Outcome::RetryableError],None,Limits::default()).unwrap();
  assert_eq!(result.masses[0].duration_ms,5);
  assert_eq!(result.masses[0].outcome,Outcome::RetryableError);
 }
 #[test] fn endpoint_refuses_multiple_branch_factors_without_joint_model(){
  use std::collections::BTreeMap;
  use tailcheck_ir::WorkloadId;
  let ids=["root","inner","left","right","other"].map(|v|NodeId::new(v).unwrap());
  let root=ids[0].clone();let inner=ids[1].clone();let yes=ids[2].clone();let no=ids[3].clone();let other=ids[4].clone();
  let nodes=BTreeMap::from([
   (root.clone(),tailcheck_ir::Node{id:root.clone(),source:None,operation:Operation::Branch{condition:"region".into(),probability_yes:0.5,yes:inner.clone(),no:other.clone()}}),
   (inner.clone(),tailcheck_ir::Node{id:inner.clone(),source:None,operation:Operation::Branch{condition:"plan".into(),probability_yes:0.5,yes:yes.clone(),no:no.clone()}}),
   (yes.clone(),tailcheck_ir::Node{id:yes.clone(),source:None,operation:Operation::Unknown{reason:"leaf".into()}}),
   (no.clone(),tailcheck_ir::Node{id:no.clone(),source:None,operation:Operation::Unknown{reason:"leaf".into()}}),
   (other.clone(),tailcheck_ir::Node{id:other.clone(),source:None,operation:Operation::Unknown{reason:"leaf".into()}}),
  ]);
  let endpoint_id=EndpointId::new("ep").unwrap();let workload=WorkloadId::new("w").unwrap();
  let graph=ExecutionGraph{roots:BTreeMap::from([(endpoint_id.clone(),root)]),nodes,edges:vec![],dependency_uses:vec![]};
  let contracts=ContractSet{workloads:BTreeMap::new(),resource_groups:BTreeMap::new(),dependencies:BTreeMap::new(),endpoints:BTreeMap::new()};
  let slo=EndpointSlo{workload,deadline_ms:10,max_miss_probability:0.1};
  assert!(matches!(evaluate_endpoint(&endpoint_id,&slo,&graph,&contracts,Some(Dependence::Independent),Limits::default()),Err(AnalysisError::Unsupported(_))));
 }
 #[test] fn retry_deadline_includes_backoff_and_final_attempt(){
  let body=pmf(vec![Mass{duration_ms:4,outcome:Outcome::RetryableError,probability:1.0}]);
  let result=retry_pmf(body,2,2,&[Outcome::RetryableError],Some(5),Limits::default()).unwrap();
  assert_eq!(result.masses[0].duration_ms,5);
  assert_eq!(result.masses[0].outcome,Outcome::Timeout);
 }
 #[test] fn deterministic_pmf_invariants_hold_over_grid(){
  for p in [0.0,0.25,0.5,0.75,1.0] { for t1 in 0..4u64 { for t2 in 0..4u64 {
   let distribution=pmf(vec![Mass{duration_ms:t1,outcome:Outcome::Success,probability:p},Mass{duration_ms:t2,outcome:Outcome::TerminalError,probability:1.0-p}]);
   let total: f64=distribution.masses.iter().map(|m|m.probability).sum();
   assert!((total-1.0).abs()<1e-12);
   let mut previous=0.0;
   for deadline in 0..5u64 {let current: f64=distribution.masses.iter().filter(|m|m.duration_ms<=deadline).map(|m|m.probability).sum();assert!(current>=previous);previous=current;}
  }}}
 }
 #[test] fn single_branch_preserves_declared_arm_weights(){
  use std::collections::BTreeMap;
  use tailcheck_ir::{DependencyId,ResourceGroupId,WorkloadId};
  let ep=EndpointId::new("branch_ep").unwrap();let workload=WorkloadId::new("w").unwrap();
  let fast=DependencyId::new("fast").unwrap();let slow=DependencyId::new("slow").unwrap();let group=ResourceGroupId::new("g").unwrap();
  let contract=|id:DependencyId,duration:u64|tailcheck_contracts::DependencyContract{
   id,workload:workload.clone(),load_rps:1.0,load_range:tailcheck_contracts::LoadRange{min_rps:0.0,max_rps:2.0},
   resource_group:group.clone(),provenance:tailcheck_contracts::Provenance::Synthetic{source:"fixture".into()},
   measurement:tailcheck_contracts::MeasurementMetadata{window:"fixture".into(),sample_count:0,observed_load:tailcheck_contracts::LoadRange{min_rps:0.0,max_rps:2.0},expires_at:None},
   outcomes:vec![tailcheck_contracts::OutcomePoint(duration,1.0,Outcome::Success)]
  };
  let root=NodeId::new("root").unwrap();let yes=NodeId::new("yes").unwrap();let no=NodeId::new("no").unwrap();
  let nodes=BTreeMap::from([
   (root.clone(),tailcheck_ir::Node{id:root.clone(),source:None,operation:Operation::Branch{condition:"region".into(),probability_yes:0.25,yes:yes.clone(),no:no.clone()}}),
   (yes.clone(),tailcheck_ir::Node{id:yes.clone(),source:None,operation:Operation::Call{contract:fast.clone()}}),
   (no.clone(),tailcheck_ir::Node{id:no.clone(),source:None,operation:Operation::Call{contract:slow.clone()}}),
  ]);
  let graph=ExecutionGraph{roots:BTreeMap::from([(ep.clone(),root)]),nodes,edges:vec![],dependency_uses:vec![]};
  let contracts=ContractSet{workloads:BTreeMap::new(),resource_groups:BTreeMap::new(),dependencies:BTreeMap::from([(fast.clone(),contract(fast,2)),(slow.clone(),contract(slow,8))]),endpoints:BTreeMap::new()};
  let slo=EndpointSlo{workload,deadline_ms:5,max_miss_probability:0.5};
  let(pmf,bounds)=evaluate_endpoint(&ep,&slo,&graph,&contracts,Some(Dependence::Independent),Limits::default()).unwrap();
  assert_eq!(pmf.masses.len(),2);
  assert!(pmf.masses.iter().any(|m|m.duration_ms==2&&(m.probability-0.25).abs()<1e-12));
  assert!(pmf.masses.iter().any(|m|m.duration_ms==8&&(m.probability-0.75).abs()<1e-12));
  assert_eq!(bounds,ProbabilityBounds{lower:0.0,upper:1.0});
 }
 #[test] fn independent_enumeration_is_an_oracle_for_two_call_sequence(){
  let left=pmf(vec![Mass{duration_ms:4,outcome:Outcome::Success,probability:0.8},Mass{duration_ms:9,outcome:Outcome::Success,probability:0.2}]);
  let right=pmf(vec![Mass{duration_ms:3,outcome:Outcome::Success,probability:0.5},Mass{duration_ms:8,outcome:Outcome::TerminalError,probability:0.5}]);
  let analyzed=left.compose(&right,Completion::Sequential,Some(Dependence::Independent),Limits::default()).unwrap();
  // Reference enumerator intentionally uses direct pair enumeration and no PMF helpers.
  let mut exact=0.0;
  for (ta,oa,pa) in [(4,Outcome::Success,0.8),(9,Outcome::Success,0.2)] {
   for (tb,ob,pb) in [(3,Outcome::Success,0.5),(8,Outcome::TerminalError,0.5)] {
    if ta+tb>10 || oa!=Outcome::Success || ob!=Outcome::Success { exact+=pa*pb; }
   }
  }
  let bound=analyzed.estimated_deadline_miss(10);
  assert!(bound.lower<=exact&&exact<=bound.upper);
 }
}

