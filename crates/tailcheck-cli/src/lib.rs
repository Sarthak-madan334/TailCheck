//! TailCheck M1 command implementation.
use clap::{Parser,Subcommand,ValueEnum};
use serde::Serialize;
use std::{fs,io::{self,Write},path::PathBuf};
use tailcheck_dsl::{parse_str,ValidatedProject};
use tailcheck_ir::Diagnostic;

#[derive(Debug,Parser)]
#[command(name="tailcheck",version,about="Validate load-scoped performance contracts and execution models")]
pub struct Args{#[arg(long,global=true,value_enum,default_value="text")]pub format:Format,#[command(subcommand)]pub command:Command}
#[derive(Debug,Clone,Copy,ValueEnum)]pub enum Format{Text,Json}
#[derive(Debug,Subcommand)]
pub enum Command{Init{#[arg(long,default_value="tailcheck.toml")]path:PathBuf,#[arg(long)]force:bool},Validate{#[arg(long,default_value="tailcheck.toml")]config:PathBuf}}

/// Executes a parsed command; return value is the documented process exit code.
pub fn run(args:Args)->u8{let stdout=io::stdout();let mut out=stdout.lock();execute(args,&mut out)}
/// Testable command handler with an injected output writer.
pub fn execute(args:Args,out:&mut impl Write)->u8{match args.command{
 Command::Init{path,force}=>init(path,force,args.format,out),
 Command::Validate{config}=>validate(config,args.format,out),
}}
fn init(path:PathBuf,force:bool,format:Format,out:&mut impl Write)->u8{
 let result=if force{fs::write(&path,STARTER)}else{use std::fs::OpenOptions;match OpenOptions::new().write(true).create_new(true).open(&path){Ok(mut f)=>f.write_all(STARTER.as_bytes()),Err(e)=>Err(e)}};
 match result{Ok(())=>{if matches!(format,Format::Json){let _=writeln!(out,r#"{{"schema_version":1,"created":true,"path":{}}}"#,json_string(&path.display().to_string()));}else{let _=writeln!(out,"Created {}",path.display());}0},Err(e)=>{let d=Diagnostic{code:"TCCLI_INIT".into(),path:path.display().to_string(),message:e.to_string()};emit_failure(format,&[d],out);3}}
}
fn validate(path:PathBuf,format:Format,out:&mut impl Write)->u8{
 let input=match fs::read_to_string(&path){Ok(v)=>v,Err(e)=>{let d=Diagnostic{code:"TCCLI_READ".into(),path:path.display().to_string(),message:format!("cannot read configuration: {e}")};emit_failure(format,&[d],out);return 3}};
 match parse_str(&input){Ok(project)=>{emit_success(format,&project,out);0},Err(errors)=>{let unsupported=errors.iter().any(|d|d.code.contains("UNSUPPORTED"));emit_failure(format,&errors,out);if unsupported{4}else{3}}}
}
#[derive(Serialize)]struct Success<'a>{schema_version:u32,valid:bool,analysis_performed:bool,endpoints:Vec<&'a str>,diagnostics:Vec<Diagnostic>}
#[derive(Serialize)]struct Failure<'a>{schema_version:u32,valid:bool,analysis_performed:bool,diagnostics:&'a[Diagnostic]}
fn emit_success(format:Format,p:&ValidatedProject,out:&mut impl Write){match format{Format::Json=>{let value=Success{schema_version:1,valid:true,analysis_performed:false,endpoints:p.contracts.endpoints.keys().map(|id|id.as_str()).collect(),diagnostics:vec![]};let _=serde_json::to_writer(&mut *out,&value);let _=writeln!(out);},Format::Text=>{let _=writeln!(out,"Configuration valid. Built {} nodes for {} endpoints.",p.graph.nodes.len(),p.graph.roots.len());let _=writeln!(out,"No SLO analysis performed; validation is not evidence of SLO compliance.");}}}
fn emit_failure(format:Format,errors:&[Diagnostic],out:&mut impl Write){match format{Format::Json=>{let value=Failure{schema_version:1,valid:false,analysis_performed:false,diagnostics:errors};let _=serde_json::to_writer(&mut *out,&value);let _=writeln!(out);},Format::Text=>for d in errors{let _=writeln!(out,"{} {}: {}",d.code,d.path,d.message);}}}
fn json_string(s:&str)->String{serde_json::to_string(s).unwrap_or_else(|_|String::from("\"\""))}

const STARTER:&str=r#"schema_version = 1

[workloads.checkout]
load_rps = 100.0
background_rps = 0.0
deployment = "demo-v1"
traffic_class = "checkout"

[resource_groups.catalog]
name = "catalog database"


[dependencies.product]
workload = "checkout"
load_rps = 100.0
resource_group = "catalog"
outcomes = [[40, 0.995, "success"], [250, 0.005, "success"]]

[dependencies.product.load_range]
min_rps = 50.0
max_rps = 150.0

[dependencies.product.provenance]
kind = "synthetic"
source = "tailcheck init example"

[dependencies.product.measurement]
window = "synthetic fixture"
sample_count = 0

[dependencies.product.measurement.observed_load]
min_rps = 50.0
max_rps = 150.0


[endpoints.checkout]
workload = "checkout"
deadline_ms = 200
max_miss_probability = 0.01

[[endpoints.checkout.operations]]
kind = "call"
contract = "product"
"#;

#[cfg(test)]mod tests{use super::*;use clap::Parser;
 #[test]fn cli_help_parses(){let a=Args::try_parse_from(["tailcheck","--help"]);assert!(a.is_err());}
 #[test]fn init_refuses_existing_file(){let p=std::env::temp_dir().join(format!("tailcheck-existing-{}.toml",std::process::id()));fs::write(&p,"keep").unwrap();let code=execute(Args{format:Format::Text,command:Command::Init{path:p.clone(),force:false}},&mut Vec::new());assert_eq!(code,3);assert_eq!(fs::read_to_string(&p).unwrap(),"keep");let _=fs::remove_file(p);}
 #[test]fn init_configuration_is_valid(){let p=tailcheck_dsl::parse_str(STARTER);assert!(p.is_ok());}
}
