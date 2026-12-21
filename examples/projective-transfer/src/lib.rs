//! Private exact candidate authorization and current projective evidence receipts.
use soul_runtime::polynomial::{
    ProjectiveCandidatePermit as Permit, ProjectiveError, ProjectiveTransferError as Error,
    ProjectiveTransferInstance as Instance, ProjectiveTransferOrigin as Origin,
    PROJECTIVE_CANDIDATE_ENVELOPE_BYTES as BYTES,
};
use std::sync::OnceLock;
const OK:u32=0;
const INVALID_AUTH:u32=1;
const UNAUTHORIZED:u32=2;
const MALFORMED:u32=3;
const MISMATCH:u32=4;
const STALE:u32=5;
const ACTIVE:u32=6;
const NO_ACTIVE:u32=7;
const CURRENT:u32=8;
const INVALID_COORD:u32=9;
const INSUFFICIENT:u32=10;
const INCONSISTENT:u32=11;
const POLE:u32=12;
const OVERFLOW:u32=13;
const MIN:i128=i128::MIN;
const MAX:i128=i128::MAX;
const Q:i128=1i128<<126;
const RATIO:[i128;4]=[0,12,1,0];
const HALF_RATIO:[i128;4]=[0,6,1,0];
const SCALE:[i128;4]=[2,0,0,1];
const MIN_SCALE:[i128;4]=[MIN,0,0,1];
type Pair=(i128,i128);

fn mathematical(error:ProjectiveError)->u32 {
    match error {
        ProjectiveError::InvalidCoordinate=>INVALID_COORD,
        ProjectiveError::Insufficient=>INSUFFICIENT,
        ProjectiveError::Inconsistent=>INCONSISTENT,
        ProjectiveError::Pole=>POLE,
        ProjectiveError::Overflow=>OVERFLOW,
    }
}
fn code(error:Error)->u32 {
    match error {
        Error::InvalidAuthorization=>INVALID_AUTH,
        Error::Unauthorized=>UNAUTHORIZED,
        Error::MalformedEnvelope=>MALFORMED,
        Error::CandidateMismatch=>MISMATCH,
        Error::StaleGeneration=>STALE,
        Error::ActiveTransfer=>ACTIVE,
        Error::NoActiveTransfer=>NO_ACTIVE,
        Error::CurrentEvidence=>CURRENT,
        Error::Mathematical(error)=>mathematical(error),
    }
}
fn words(output:&mut Vec<u32>,value:i128) {
    for bytes in value.to_le_bytes().chunks_exact(4) {
        output.push(u32::from_le_bytes(bytes.try_into().unwrap()));
    }
}
fn wide(output:&mut Vec<u32>,value:u64) { output.extend([value as u32,(value>>32) as u32]); }
fn pair(output:&mut Vec<u32>,value:Pair){words(output,value.0);words(output,value.1);}
fn matrix(output:&mut Vec<u32>,value:[i128;4]){for n in value{words(output,n);}}
fn bytes(output:&mut Vec<u32>,value:&[u8]){output.push(value.len() as u32);output.extend(value.iter().map(|&b|b as u32));}
fn record(output:&mut Vec<u32>,case:u32,kind:u32,index:u32,fields:&[u32]) {
    output.extend([case,kind,index,fields.len() as u32]);output.extend_from_slice(fields);
}
fn snapshot(output:&mut Vec<u32>,state:&Instance) {
    let inspection=state.inspection();
    let (origin,source,generation)=match inspection.origin {
        Origin::Local=>(0,0,0),
        Origin::AuthorizedCandidate{source,generation}=>(1,source,generation),
    };
    output.push(origin);wide(output,source);wide(output,generation);
    output.extend([inspection.distinct_input_lower_bound as u32,inspection.supported as u32,
        inspection.failure.map_or(OK,mathematical)]);
    wide(output,state.generation_floor());
    let active=state.active_generation();output.push(active.is_some() as u32);wide(output,active.unwrap_or(0));
}
#[derive(Clone,Copy)]
struct NamedPermit{ id:u32, permit:Permit }
fn permit(output:&mut Vec<u32>,id:u32,scope:u64,source:u64,recipient:u64,generation:u64,coefficients:[i128;4])->Option<NamedPermit> {
    let mut fields=Vec::new();
    for v in [scope,source,recipient,generation]{wide(&mut fields,v);}
    matrix(&mut fields,coefficients);
    let result=Permit::new(scope,source,recipient,generation,coefficients);
    fields.push(result.as_ref().err().copied().map_or(OK,code));
    record(output,0,0,id,&fields);
    result.ok().map(|permit|NamedPermit{id,permit})
}
struct Case { id:u32, next:u32, state:Instance }
fn open(output:&mut Vec<u32>,id:u32,scope:u64,identity:u64,floor:u64)->Option<Case> {
    let mut fields=Vec::new();for v in [scope,identity,floor]{wide(&mut fields,v);}
    let result=Instance::new(scope,identity,floor);
    fields.push(result.as_ref().err().copied().map_or(OK,code));
    if let Ok(state)=&result{snapshot(&mut fields,state);}
    record(output,id,1,0,&fields);
    result.ok().map(|state|Case{id,next:1,state})
}
impl Case {
    fn finish(&mut self,output:&mut Vec<u32>,kind:u32,mut fields:Vec<u32>) {
        snapshot(&mut fields,&self.state);record(output,self.id,kind,self.next,&fields);self.next+=1;
    }
    fn observe(&mut self,output:&mut Vec<u32>,x:Pair,y:Pair) {
        let mut fields=Vec::new();pair(&mut fields,x);pair(&mut fields,y);
        let result=self.state.observe(x,y);fields.push(result.err().map_or(OK,code));
        self.finish(output,2,fields);
    }
    fn observations(&mut self,output:&mut Vec<u32>,rows:&[(Pair,Pair)]) {
        for &(x,y) in rows{self.observe(output,x,y);}
    }
    fn eval(&mut self,output:&mut Vec<u32>,x:Pair) {
        let mut fields=Vec::new();pair(&mut fields,x);
        let (status,value)=match self.state.evaluate_rational(x.0,x.1){
            Ok(value)=>(OK,value),Err(error)=>(code(error),(0,0)),
        };fields.push(status);pair(&mut fields,value);self.finish(output,3,fields);
    }
    fn export(&mut self,output:&mut Vec<u32>,permit:NamedPermit)->Option<[u8;BYTES]> {
        let result=self.state.export(permit.permit);
        let mut fields=vec![permit.id,result.as_ref().err().copied().map_or(OK,code)];
        if let Ok(value)=&result {bytes(&mut fields,value);}else{bytes(&mut fields,&[]);}
        self.finish(output,4,fields);result.ok()
    }
    fn import(&mut self,output:&mut Vec<u32>,permit:NamedPermit,value:&[u8]) {
        let mut fields=vec![permit.id];bytes(&mut fields,value);
        fields.push(self.state.import(permit.permit,value).err().map_or(OK,code));
        self.finish(output,5,fields);
    }
    fn reset(&mut self,output:&mut Vec<u32>) {self.state.reset_current();self.finish(output,6,Vec::new());}
    fn revoke(&mut self,output:&mut Vec<u32>,permit:NamedPermit) {
        let (status,generation)=match self.state.revoke(permit.permit){
            Ok(generation)=>(OK,generation),Err(error)=>(code(error),0),
        };
        let mut fields=vec![permit.id,status];wide(&mut fields,generation);self.finish(output,7,fields);
    }
}

pub fn results()->Vec<u32>{
    let mut out=Vec::new();
    let p=permit(&mut out,1,7,101,202,11,RATIO).unwrap();
    let stale=permit(&mut out,2,7,101,202,10,RATIO).unwrap();
    let next=permit(&mut out,3,7,101,202,12,RATIO).unwrap();
    let wrong_scope=permit(&mut out,4,8,101,202,11,RATIO).unwrap();
    let wrong_source=permit(&mut out,5,7,999,202,11,RATIO).unwrap();
    let wrong_recipient=permit(&mut out,6,7,101,303,11,RATIO).unwrap();
    let wrong_coeff=permit(&mut out,7,7,101,202,11,HALF_RATIO).unwrap();
    let imported_export=permit(&mut out,8,7,202,404,13,RATIO).unwrap();
    let fallback_export=permit(&mut out,9,7,202,404,13,HALF_RATIO).unwrap();
    let scale=permit(&mut out,10,7,102,203,20,SCALE).unwrap();
    let min=permit(&mut out,11,7,103,204,30,MIN_SCALE).unwrap();
    let high=permit(&mut out,12,u64::MAX-3,u64::MAX-2,u64::MAX-1,u64::MAX,RATIO).unwrap();
    // Candidate validation permits only canonical invertible matrices, not
    // prior observations, and no actual source law is asserted for these
    // host-authored extreme or invalid constructor diagnostics.
    for (id,scope,source,recipient,generation,matrix) in [
        (20,7,101,202,11,[MAX,MAX-1,MAX-1,MAX-2]),
        (21,7,101,202,11,[MIN,1,MIN,2]),
        (22,7,101,202,11,[MIN,MIN,1,1]),
        (23,7,101,202,11,[MIN,0,-1,0]),
        (24,7,101,202,11,[0,0,0,0]),
        (25,7,101,202,11,[0,0,1,1]),
        (26,7,101,202,11,[-1,0,0,-1]),
        (27,7,101,202,11,[2,0,0,2]),
        (28,7,101,202,11,[0,1,1,0]),
        (29,7,101,202,11,[0,-1,-1,0]),
        (30,0,101,202,11,RATIO),
        (31,7,0,202,11,RATIO),
        (32,7,101,0,11,RATIO),
        (33,7,101,202,0,RATIO),
        (34,7,101,101,11,RATIO),
        (35,u64::MAX,101,202,u64::MAX,RATIO),
    ]{let _=permit(&mut out,id,scope,source,recipient,generation,matrix);}
    let _=open(&mut out,90,0,202,10);
    let _=open(&mut out,91,7,0,10);

    // Actual locally acquired 12/x donor and authorizations.
    let mut donor=open(&mut out,100,7,101,0).unwrap();
    donor.eval(&mut out,(1,1));donor.export(&mut out,p);
    donor.observations(&mut out,&[((1,1),(12,1)),((2,1),(6,1)),((3,1),(4,1)),((6,2),(8,2))]);
    donor.export(&mut out,p);donor.observe(&mut out,(0,0),(7,1));donor.observe(&mut out,(4,1),(3,1));
    let wire=donor.export(&mut out,p).unwrap();
    let stale_wire=donor.export(&mut out,stale).unwrap();
    let next_wire=donor.export(&mut out,next).unwrap();
    let other_wire=donor.export(&mut out,wrong_recipient).unwrap();
    donor.export(&mut out,wrong_scope);donor.export(&mut out,wrong_source);donor.export(&mut out,wrong_coeff);
    donor.eval(&mut out,(0,1));donor.eval(&mut out,(5,1));
    donor.observe(&mut out,(5,1),(3,1));donor.export(&mut out,p);donor.eval(&mut out,(1,1));

    // Target A: exact byte-bound authorization, malformed/tampered wire,
    // distinct current support, query refusal vs sticky actual observation.
    let mut target=open(&mut out,101,7,202,10).unwrap();
    target.eval(&mut out,(1,1));target.revoke(&mut out,p);
    target.import(&mut out,wrong_scope,&wire);target.import(&mut out,wrong_recipient,&other_wire);
    target.import(&mut out,stale,&stale_wire);target.import(&mut out,wrong_source,&wire);
    target.import(&mut out,wrong_coeff,&wire);target.import(&mut out,p,&wire[..BYTES-1]);
    let mut long=wire.to_vec();long.push(0);target.import(&mut out,p,&long);
    for index in [0,4,5,7,8,15,16,23,24,31,32,39,40,56,72,88,103]{let mut damaged=wire;damaged[index]^=1;target.import(&mut out,p,&damaged);}
    target.import(&mut out,p,&wire);target.import(&mut out,next,&next_wire);
    target.export(&mut out,imported_export);target.eval(&mut out,(1,1));
    target.observations(&mut out,&[((1,1),(12,1)),((2,1),(6,1)),((3,1),(4,1)),((6,2),(8,2))]);
    target.observe(&mut out,(0,0),(7,1));target.eval(&mut out,(5,1));target.observe(&mut out,(4,1),(3,1));
    target.eval(&mut out,(5,1));target.eval(&mut out,(0,1));target.eval(&mut out,(MIN,-1));target.eval(&mut out,(1,1));
    target.export(&mut out,imported_export);target.observe(&mut out,(2,1),(7,1));target.eval(&mut out,(1,1));
    target.observe(&mut out,(6,1),(2,1));target.export(&mut out,imported_export);
    target.revoke(&mut out,next);target.revoke(&mut out,wrong_coeff);
    target.reset(&mut out);target.eval(&mut out,(1,1));
    target.observations(&mut out,&[((6,1),(2,1)),((12,1),(1,1)),((-1,1),(-12,1)),((-2,1),(-6,1))]);
    target.eval(&mut out,(4,1));target.revoke(&mut out,p);target.eval(&mut out,(4,1));
    target.revoke(&mut out,p);target.import(&mut out,p,&wire);target.import(&mut out,next,&next_wire);
    target.observe(&mut out,(1,1),(12,1));target.reset(&mut out);target.revoke(&mut out,next);
    // Fresh current replay with a different authorized relation, not any donor data.
    target.observations(&mut out,&[((1,1),(6,1)),((2,1),(3,1)),((3,1),(2,1)),((6,1),(1,1))]);
    target.eval(&mut out,(4,1));target.export(&mut out,imported_export);target.export(&mut out,fallback_export);
    target.import(&mut out,next,&next_wire);

    // Independent counterfactual current world with the same donor bytes and
    // same first three actual pairs but a changed fourth pair, then fresh replay
    // of those actual four current pairs (no donor-observation transfer).
    let mut changed=open(&mut out,102,7,202,10).unwrap();
    changed.import(&mut out,p,&wire);
    let rows=[((1,1),(12,1)),((2,1),(6,1)),((3,1),(4,1)),((4,1),(99,1))];
    changed.observations(&mut out,&rows);changed.eval(&mut out,(1,1));
    changed.revoke(&mut out,p);changed.observations(&mut out,&rows);changed.eval(&mut out,(1,1));
    changed.import(&mut out,next,&next_wire);changed.reset(&mut out);changed.import(&mut out,next,&next_wire);
    changed.eval(&mut out,(1,1));changed.revoke(&mut out,next);

    // No import into a local nonempty or blocked current task, including
    // a local repeated-output contradiction. Reset clears that task only.
    let mut occupied=open(&mut out,103,7,202,10).unwrap();
    occupied.observe(&mut out,(0,1),(0,1));occupied.import(&mut out,p,&wire);
    occupied.observe(&mut out,(1,1),(0,1));occupied.import(&mut out,p,&wire);
    occupied.reset(&mut out);occupied.import(&mut out,p,&wire);occupied.revoke(&mut out,p);
    occupied.import(&mut out,p,&wire);

    // Checked overflow in a query is not an observation; an actual matching
    // finite row whose prescribed evaluation exhausts blocks current support.
    let mut donor_scale=open(&mut out,104,7,102,0).unwrap();
    let scale_rows=[((0,1),(0,1)),((1,1),(2,1)),((2,1),(4,1)),((3,1),(6,1))];
    donor_scale.observations(&mut out,&scale_rows);let scale_wire=donor_scale.export(&mut out,scale).unwrap();
    let mut target_scale=open(&mut out,105,7,203,19).unwrap();
    target_scale.import(&mut out,scale,&scale_wire);target_scale.observations(&mut out,&scale_rows);
    // Raw malformed coordinates take priority over sign-normalization
    // exhaustion in the other coordinate, without poisoning four supports.
    target_scale.observe(&mut out,(MIN,-1),(0,0));
    target_scale.observe(&mut out,(0,0),(MIN,-1));
    target_scale.eval(&mut out,(MAX,2));target_scale.eval(&mut out,(3,2));
    target_scale.observe(&mut out,(MAX,2),(MAX,1));target_scale.eval(&mut out,(3,2));
    target_scale.observe(&mut out,(0,0),(0,1));target_scale.reset(&mut out);
    target_scale.observe(&mut out,(0,0),(0,1));target_scale.observe(&mut out,(1,1),(2,0));
    target_scale.observe(&mut out,(MIN,-1),(0,1));target_scale.eval(&mut out,(1,1));
    target_scale.reset(&mut out);target_scale.observations(&mut out,&scale_rows);
    target_scale.eval(&mut out,(MIN,2));target_scale.revoke(&mut out,scale);
    target_scale.observations(&mut out,&[((0,1),(0,1)),((1,1),(1,1)),((2,1),(2,1)),((3,1),(3,1))]);
    target_scale.eval(&mut out,(MAX,1));

    // Signed minimum acquired candidate bytes, with entirely different current
    // supporting rational inputs and actual checked overflow on a later row.
    let mut donor_min=open(&mut out,106,7,103,0).unwrap();
    donor_min.observations(&mut out,&[((0,1),(0,1)),((1,Q),(-2,1)),((1,Q/2),(-4,1)),((1,Q/4),(-8,1))]);
    let min_wire=donor_min.export(&mut out,min).unwrap();
    let mut target_min=open(&mut out,107,7,204,29).unwrap();
    target_min.import(&mut out,min,&min_wire);
    target_min.observations(&mut out,&[((1,Q/8),(-16,1)),((1,Q/16),(-32,1)),((1,Q/32),(-64,1)),((1,Q/64),(-128,1))]);
    target_min.eval(&mut out,(1,1));target_min.eval(&mut out,(-1,Q));target_min.eval(&mut out,(1,Q));
    target_min.observe(&mut out,(-1,Q),(2,1));target_min.eval(&mut out,(1,1));target_min.revoke(&mut out,min);
    target_min.import(&mut out,min,&min_wire);target_min.eval(&mut out,(1,1));

    // Two new independent-coordinate relabelings of the same donor, with
    // different current laws and poles. Only actual current fallback can
    // recover them; the old candidate bytes alone do not select either.
    let mut relabeled_a=open(&mut out,108,7,202,10).unwrap();
    let a_rows=[((4,1),(7,1)),((5,1),(4,1)),((6,1),(3,1)),((9,1),(2,1))];
    relabeled_a.import(&mut out,p,&wire);relabeled_a.observe(&mut out,a_rows[0].0,a_rows[0].1);
    relabeled_a.eval(&mut out,(4,1));relabeled_a.revoke(&mut out,p);
    relabeled_a.observations(&mut out,&a_rows);relabeled_a.eval(&mut out,(3,1));relabeled_a.eval(&mut out,(2,1));
    let mut relabeled_b=open(&mut out,109,7,202,10).unwrap();
    let b_rows=[((3,1),(9,1)),((7,1),(5,1)),((1,1),(-1,1)),((-3,1),(3,1))];
    relabeled_b.import(&mut out,p,&wire);relabeled_b.observe(&mut out,b_rows[0].0,b_rows[0].1);
    relabeled_b.eval(&mut out,(3,1));relabeled_b.revoke(&mut out,p);
    relabeled_b.observations(&mut out,&b_rows);relabeled_b.eval(&mut out,(2,1));relabeled_b.eval(&mut out,(5,1));

    // Complete wide identity and generation fields, including the maximum
    // durable floor which cannot admit an equal generation again.
    let mut high_donor=open(&mut out,110,u64::MAX-3,u64::MAX-2,0).unwrap();
    high_donor.observations(&mut out,&[((1,1),(12,1)),((2,1),(6,1)),((3,1),(4,1)),((4,1),(3,1))]);
    let high_wire=high_donor.export(&mut out,high).unwrap();
    let mut high_target=open(&mut out,111,u64::MAX-3,u64::MAX-1,u64::MAX-1).unwrap();
    high_target.import(&mut out,high,&high_wire);high_target.eval(&mut out,(1,1));
    high_target.revoke(&mut out,high);high_target.import(&mut out,high,&high_wire);high_target.eval(&mut out,(1,1));
    out
}

pub fn sizes()->[u32;2]{[core::mem::size_of::<Permit>() as u32,core::mem::size_of::<Instance>() as u32]}
static WORDS:OnceLock<Vec<u32>>=OnceLock::new();
#[no_mangle]pub extern "C" fn fixture_word_count()->u32{WORDS.get_or_init(results).len() as u32}
#[no_mangle]pub extern "C" fn fixture_word(index:u32)->u32{WORDS.get_or_init(results).get(index as usize).copied().unwrap_or(u32::MAX)}
#[no_mangle]pub extern "C" fn fixture_size(index:u32)->u32{sizes().get(index as usize).copied().unwrap_or(0)}
