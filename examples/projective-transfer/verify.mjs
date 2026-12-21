import {readFileSync} from 'node:fs'
import assert from 'node:assert/strict'

const C={ok:0,invalidAuthorization:1,unauthorized:2,malformedEnvelope:3,candidateMismatch:4,staleGeneration:5,activeTransfer:6,noActiveTransfer:7,currentEvidence:8,invalidCoordinate:9,insufficient:10,inconsistent:11,pole:12,overflow:13}
const MIN=-(1n<<127n),MAX=(1n<<127n)-1n,Q=1n<<126n,U64=(1n<<64n)-1n,MASK=(1n<<32n)-1n
const RATIO=[0n,12n,1n,0n],HALF=[0n,6n,1n,0n],SCALE=[2n,0n,0n,1n],MIN_SCALE=[MIN,0n,0n,1n]
const abs=n=>n<0n?-n:n
class Refusal extends Error{constructor(status){super(`refusal ${status}`);this.status=status}}
function check(n){if(n<MIN||n>MAX)throw new Refusal(C.overflow);return n}
function gcd(a,b){a=abs(a);b=abs(b);while(b)[a,b]=[b,a%b];return a}
function rational([n,d]){
    n=BigInt(n);d=BigInt(d);if(!d)throw new Refusal(C.invalidCoordinate)
    const g=gcd(n,d);n/=g;d/=g;if(d<0n){n=-n;d=-d}
    return [check(n),check(d)]
}
const same=(a,b)=>a.length===b.length&&a.every((v,i)=>v===b[i])
function canonical(matrix){
    const divisor=matrix.reduce(gcd,0n);assert.notEqual(divisor,0n)
    let result=matrix.map(x=>x/divisor)
    if(result.includes(MAX+1n))result=result.map(x=>-x)
    if(!result.includes(MIN)&&result.find(x=>x!==0n)<0n)result=result.map(x=>-x)
    result.forEach(check);return result
}
function det3([[a,b,c],[d,e,f],[g,h,i]]){return a*(e*i-f*h)-b*(d*i-f*g)+c*(d*h-e*g)}
function candidateValid(matrix){
    const [a,b,c,d]=matrix
    // Independent unbounded determinant, deliberately not the production row-key test.
    return a*d-b*c!==0n && matrix.reduce(gcd,0n)===1n &&
        (matrix.includes(MIN)||matrix.find(v=>v!==0n)>0n)
}
function fit(anchors){
    const features=anchors.map(([[u,v],[r,s]])=>[s*u,s*v,-r*u,-r*v])
    const coefficients=canonical(Array.from({length:4},(_,col)=>(col%2?-1n:1n)*det3(features.map(row=>row.filter((_,j)=>j!==col)))))
    assert.ok(candidateValid(coefficients))
    for(const [x,y] of anchors)verifyPair(coefficients,x,y)
    return coefficients
}
function checkedValue([a,b,c,d],[u,v]){
    const numerator=check(check(a*u)+check(b*v)),denominator=check(check(c*u)+check(d*v))
    if(!denominator)throw new Refusal(C.pole)
    return rational([numerator,denominator])
}
function verifyPair(matrix,x,y){
    try{if(!same(checkedValue(matrix,x),y))throw new Refusal(C.inconsistent)}
    catch(error){if(error instanceof Refusal&&error.status===C.pole)throw new Refusal(C.inconsistent);throw error}
}
const p=(n,d=1)=>[BigInt(n),BigInt(d)]
const O=(x,y)=>[p(...x),p(...y)]
function encoded(n,count){let u=BigInt.asUintN(8*count,BigInt(n)),out=[];for(let i=0;i<count;i++){out.push(Number(u&255n));u>>=8n}return out}
const HEADER=[83,85,76,80,1,0,0,0]
function envelope(permit){return [...HEADER,...[permit.scope,permit.source,permit.recipient,permit.generation].flatMap(x=>encoded(x,8)),...permit.matrix.flatMap(x=>encoded(x,16))]}
function permitEqual(a,b){return same(envelope(a),envelope(b))}
function words(value,count=4){let u=BigInt.asUintN(32*count,BigInt(value)),out=[];for(let i=0;i<count;i++){out.push(Number(u&MASK));u>>=32n}return out}
const pairWords=x=>x.flatMap(n=>words(n)),byteWords=x=>[x.length,...x],textPair=x=>x.map(String)
const expected=[],records=[],operationCounts={},statusCounts={}
function record(caseId,kind,index,fields,detail){expected.push(caseId,kind,index,fields.length,...fields);records.push({case:caseId,kind,index,...detail});operationCounts[kind]=(operationCounts[kind]??0)+1;if(detail.status!==undefined)statusCounts[`${kind}:${detail.status}`]=(statusCounts[`${kind}:${detail.status}`]??0)+1}
function permit(id,scope,source,recipient,generation,matrix){
    scope=BigInt(scope);source=BigInt(source);recipient=BigInt(recipient);generation=BigInt(generation);matrix=matrix.map(BigInt)
    const valid=scope!==0n&&source!==0n&&recipient!==0n&&source!==recipient&&generation!==0n&&candidateValid(matrix)
    const status=valid?C.ok:C.invalidAuthorization
    record(0,0,id,[...[scope,source,recipient,generation].flatMap(x=>words(x,2)),...matrix.flatMap(x=>words(x)),status],{scope:String(scope),source:String(source),recipient:String(recipient),generation:String(generation),matrix:matrix.map(String),status})
    return valid?{id,scope,source,recipient,generation,matrix}:null
}
const permit1=permit(1,7,101,202,11,RATIO),stale=permit(2,7,101,202,10,RATIO),next=permit(3,7,101,202,12,RATIO)
const wrongScope=permit(4,8,101,202,11,RATIO),wrongSource=permit(5,7,999,202,11,RATIO),wrongRecipient=permit(6,7,101,303,11,RATIO)
const wrongCoeff=permit(7,7,101,202,11,HALF),importedExport=permit(8,7,202,404,13,RATIO),fallbackExport=permit(9,7,202,404,13,HALF)
const scale=permit(10,7,102,203,20,SCALE),min=permit(11,7,103,204,30,MIN_SCALE),high=permit(12,U64-3n,U64-2n,U64-1n,U64,RATIO)
for(const args of [
    [20,7,101,202,11,[MAX,MAX-1n,MAX-1n,MAX-2n]],
    [21,7,101,202,11,[MIN,1,MIN,2]],
    [22,7,101,202,11,[MIN,MIN,1,1]],
    [23,7,101,202,11,[MIN,0,-1,0]],
    [24,7,101,202,11,[0,0,0,0]],
    [25,7,101,202,11,[0,0,1,1]],
    [26,7,101,202,11,[-1,0,0,-1]],
    [27,7,101,202,11,[2,0,0,2]],
    [28,7,101,202,11,[0,1,1,0]],
    [29,7,101,202,11,[0,-1,-1,0]],
    [30,0,101,202,11,RATIO],
    [31,7,0,202,11,RATIO],
    [32,7,101,0,11,RATIO],
    [33,7,101,202,0,RATIO],
    [34,7,101,101,11,RATIO],
    [35,U64,101,202,U64,RATIO],
])permit(...args)
function freshLocal(){return {anchors:[],candidate:null,supported:false}}
function inspect(state){
    const active=state.active,distinct=active?state.importedInputs.length:state.local.supported?4:state.local.anchors.length
    return {origin:active?'authorized':'local',source:active?String(active.source):'0',generation:active?String(active.generation):'0',
        distinctInputLowerBound:distinct,supported:state.failure===C.ok&&distinct>=4,failure:state.failure,generationFloor:String(state.floor),activeGeneration:active?String(active.generation):null}
}
function snapshot(state){
    const view=inspect(state),active=state.active
    return [active?1:0,...words(active?.source??0n,2),...words(active?.generation??0n,2),view.distinctInputLowerBound,+view.supported,view.failure,
        ...words(state.floor,2),active?1:0,...words(active?.generation??0n,2)]
}
function normalizeRow(x,y){return [rational(x),rational(y)]}
function localObserve(local,x,y){
    for(const [px,py] of local.anchors){
        if(same(x,px)){if(!same(y,py))throw new Refusal(C.inconsistent);return}
        if(same(y,py))throw new Refusal(C.inconsistent)
    }
    if(local.candidate){verifyPair(local.candidate,x,y);local.supported=true;return}
    const anchors=[...local.anchors,[x,y]]
    const candidate=anchors.length===3?fit(anchors):null
    local.anchors=anchors;local.candidate=candidate
}
function stateObserve(state,x,y){
    if(state.failure!==C.ok)return state.failure
    if(x[1]===0n||y[1]===0n)return C.invalidCoordinate
    try{
        const [rx,ry]=normalizeRow(x,y)
        if(state.active){
            verifyPair(state.active.matrix,rx,ry)
            if(state.importedInputs.length<4&&!state.importedInputs.some(v=>same(v,rx)))state.importedInputs.push(rx)
        }else localObserve(state.local,rx,ry)
        return C.ok
    }catch(error){
        if(!(error instanceof Refusal))throw error
        if(error.status===C.inconsistent||error.status===C.overflow)state.failure=error.status
        return error.status
    }
}
function stateEval(state,x){
    let status=C.ok,value=[0n,0n]
    try{
        if(state.failure!==C.ok)throw new Refusal(state.failure)
        if(state.active&&state.importedInputs.length<4||!state.active&&!state.local.supported)throw new Refusal(C.insufficient)
        value=checkedValue(state.active?.matrix??state.local.candidate,rational(x))
    }catch(error){if(!(error instanceof Refusal))throw error;status=error.status}
    return {status,value}
}
function stateExport(state,permit){
    if(permit.scope!==state.scope||permit.source!==state.identity)return {status:C.unauthorized,wire:[]}
    if(state.active)return {status:C.currentEvidence,wire:[]}
    if(state.failure!==C.ok)return {status:state.failure,wire:[]}
    if(!state.local.supported)return {status:C.insufficient,wire:[]}
    if(!same(state.local.candidate,permit.matrix))return {status:C.candidateMismatch,wire:[]}
    return {status:C.ok,wire:envelope(permit)}
}
function stateImport(state,permit,wire){
    if(permit.scope!==state.scope||permit.recipient!==state.identity)return C.unauthorized
    if(state.active)return C.activeTransfer
    if(permit.generation<=state.floor)return C.staleGeneration
    if(wire.length!==104||!same(wire.slice(0,8),HEADER))return C.malformedEnvelope
    if(!same(wire,envelope(permit)))return C.unauthorized
    if(state.local.anchors.length||state.failure!==C.ok)return C.currentEvidence
    state.active=permit;state.floor=permit.generation;return C.ok
}
function stateReset(state){state.local=freshLocal();state.importedInputs=[];state.failure=C.ok}
function stateRevoke(state,permit){
    if(!state.active)return {status:C.noActiveTransfer,generation:0n}
    if(!permitEqual(state.active,permit))return {status:C.unauthorized,generation:0n}
    state.active=null;stateReset(state);return {status:C.ok,generation:state.floor}
}
const cases=[]
class Case{
    constructor(id,scope,identity,floor){
        scope=BigInt(scope);identity=BigInt(identity);floor=BigInt(floor)
        this.id=id;this.next=1;this.state={scope,identity,floor,active:null,local:freshLocal(),importedInputs:[],failure:C.ok}
        const status=scope&&identity?C.ok:C.invalidAuthorization
        record(id,1,0,[...[scope,identity,floor].flatMap(v=>words(v,2)),status,...(status===C.ok?snapshot(this.state):[])],{scope:String(scope),identity:String(identity),floor:String(floor),status,state:status===C.ok?inspect(this.state):null})
        cases.push(this)
    }
    finish(kind,fields,detail){record(this.id,kind,this.next++,[...fields,...snapshot(this.state)],{...detail,state:inspect(this.state)})}
    observe(x,y){x=p(...x);y=p(...y);const status=stateObserve(this.state,x,y);this.finish(2,[...pairWords(x),...pairWords(y),status],{input:textPair(x),output:textPair(y),status})}
    observations(rows){for(const [x,y] of rows)this.observe(x,y)}
    eval(x){x=p(...x);const {status,value}=stateEval(this.state,x);this.finish(3,[...pairWords(x),status,...pairWords(value)],{input:textPair(x),status,value:textPair(value)})}
    export(permit){const {status,wire}=stateExport(this.state,permit);this.finish(4,[permit.id,status,...byteWords(wire)],{permit:permit.id,status,wire});return wire}
    import(permit,wire){const status=stateImport(this.state,permit,wire);this.finish(5,[permit.id,...byteWords(wire),status],{permit:permit.id,status,wire})}
    reset(){stateReset(this.state);this.finish(6,[],{})}
    revoke(permit){const {status,generation}=stateRevoke(this.state,permit);this.finish(7,[permit.id,status,...words(generation,2)],{permit:permit.id,status,returnedGeneration:String(generation)})}
}
new Case(90,0,202,10);new Case(91,7,0,10)
const donor=new Case(100,7,101,0)
donor.eval([1,1]);donor.export(permit1)
donor.observations([O([1,1],[12,1]),O([2,1],[6,1]),O([3,1],[4,1]),O([6,2],[8,2])])
donor.export(permit1);donor.observe([0,0],[7,1]);donor.observe([4,1],[3,1])
const wire=donor.export(permit1),staleWire=donor.export(stale),nextWire=donor.export(next),otherWire=donor.export(wrongRecipient)
donor.export(wrongScope);donor.export(wrongSource);donor.export(wrongCoeff)
donor.eval([0,1]);donor.eval([5,1]);donor.observe([5,1],[3,1]);donor.export(permit1);donor.eval([1,1])
const target=new Case(101,7,202,10)
target.eval([1,1]);target.revoke(permit1)
target.import(wrongScope,wire);target.import(wrongRecipient,otherWire);target.import(stale,staleWire);target.import(wrongSource,wire)
target.import(wrongCoeff,wire);target.import(permit1,wire.slice(0,-1));target.import(permit1,[...wire,0])
for(const offset of [0,4,5,7,8,15,16,23,24,31,32,39,40,56,72,88,103]){const damaged=[...wire];damaged[offset]^=1;target.import(permit1,damaged)}
target.import(permit1,wire);target.import(next,nextWire);target.export(importedExport);target.eval([1,1])
target.observations([O([1,1],[12,1]),O([2,1],[6,1]),O([3,1],[4,1]),O([6,2],[8,2])])
target.observe([0,0],[7,1]);target.eval([5,1]);target.observe([4,1],[3,1])
target.eval([5,1]);target.eval([0,1]);target.eval([MIN,-1]);target.eval([1,1]);target.export(importedExport)
target.observe([2,1],[7,1]);target.eval([1,1]);target.observe([6,1],[2,1]);target.export(importedExport)
target.revoke(next);target.revoke(wrongCoeff);target.reset();target.eval([1,1])
target.observations([O([6,1],[2,1]),O([12,1],[1,1]),O([-1,1],[-12,1]),O([-2,1],[-6,1])])
target.eval([4,1]);target.revoke(permit1);target.eval([4,1]);target.revoke(permit1);target.import(permit1,wire);target.import(next,nextWire)
target.observe([1,1],[12,1]);target.reset();target.revoke(next)
target.observations([O([1,1],[6,1]),O([2,1],[3,1]),O([3,1],[2,1]),O([6,1],[1,1])])
target.eval([4,1]);target.export(importedExport);target.export(fallbackExport);target.import(next,nextWire)
const changed=new Case(102,7,202,10)
changed.import(permit1,wire)
const changedRows=[O([1,1],[12,1]),O([2,1],[6,1]),O([3,1],[4,1]),O([4,1],[99,1])]
changed.observations(changedRows);changed.eval([1,1]);changed.revoke(permit1);changed.observations(changedRows);changed.eval([1,1])
changed.import(next,nextWire);changed.reset();changed.import(next,nextWire);changed.eval([1,1]);changed.revoke(next)
const occupied=new Case(103,7,202,10)
occupied.observe([0,1],[0,1]);occupied.import(permit1,wire);occupied.observe([1,1],[0,1]);occupied.import(permit1,wire)
occupied.reset();occupied.import(permit1,wire);occupied.revoke(permit1);occupied.import(permit1,wire)
const donorScale=new Case(104,7,102,0),scaleRows=[O([0,1],[0,1]),O([1,1],[2,1]),O([2,1],[4,1]),O([3,1],[6,1])]
donorScale.observations(scaleRows);const scaleWire=donorScale.export(scale)
const targetScale=new Case(105,7,203,19)
targetScale.import(scale,scaleWire);targetScale.observations(scaleRows);targetScale.observe([MIN,-1],[0,0]);targetScale.observe([0,0],[MIN,-1]);targetScale.eval([MAX,2]);targetScale.eval([3,2])
targetScale.observe([MAX,2],[MAX,1]);targetScale.eval([3,2]);targetScale.observe([0,0],[0,1]);targetScale.reset()
targetScale.observe([0,0],[0,1]);targetScale.observe([1,1],[2,0]);targetScale.observe([MIN,-1],[0,1]);targetScale.eval([1,1])
targetScale.reset();targetScale.observations(scaleRows);targetScale.eval([MIN,2]);targetScale.revoke(scale)
targetScale.observations([O([0,1],[0,1]),O([1,1],[1,1]),O([2,1],[2,1]),O([3,1],[3,1])]);targetScale.eval([MAX,1])
const donorMin=new Case(106,7,103,0)
donorMin.observations([O([0,1],[0,1]),O([1,Q],[-2,1]),O([1,Q/2n],[-4,1]),O([1,Q/4n],[-8,1])]);const minWire=donorMin.export(min)
const targetMin=new Case(107,7,204,29)
targetMin.import(min,minWire);targetMin.observations([O([1,Q/8n],[-16,1]),O([1,Q/16n],[-32,1]),O([1,Q/32n],[-64,1]),O([1,Q/64n],[-128,1])])
targetMin.eval([1,1]);targetMin.eval([-1,Q]);targetMin.eval([1,Q]);targetMin.observe([-1,Q],[2,1]);targetMin.eval([1,1]);targetMin.revoke(min)
targetMin.import(min,minWire);targetMin.eval([1,1])
const relabeledA=new Case(108,7,202,10),aRows=[O([4,1],[7,1]),O([5,1],[4,1]),O([6,1],[3,1]),O([9,1],[2,1])]
relabeledA.import(permit1,wire);relabeledA.observe(...aRows[0]);relabeledA.eval([4,1]);relabeledA.revoke(permit1)
relabeledA.observations(aRows);relabeledA.eval([3,1]);relabeledA.eval([2,1])
const relabeledB=new Case(109,7,202,10),bRows=[O([3,1],[9,1]),O([7,1],[5,1]),O([1,1],[-1,1]),O([-3,1],[3,1])]
relabeledB.import(permit1,wire);relabeledB.observe(...bRows[0]);relabeledB.eval([3,1]);relabeledB.revoke(permit1)
relabeledB.observations(bRows);relabeledB.eval([2,1]);relabeledB.eval([5,1])
const highDonor=new Case(110,U64-3n,U64-2n,0)
highDonor.observations([O([1,1],[12,1]),O([2,1],[6,1]),O([3,1],[4,1]),O([4,1],[3,1])]);const highWire=highDonor.export(high)
const highTarget=new Case(111,U64-3n,U64-1n,U64-1n)
highTarget.import(high,highWire);highTarget.eval([1,1]);highTarget.revoke(high);highTarget.import(high,highWire);highTarget.eval([1,1])

const has=(caseId,kind,status,predicate=()=>true)=>records.some(r=>r.case===caseId&&r.kind===kind&&r.status===status&&predicate(r))
assert.ok(has(0,0,C.ok,r=>r.index===20));assert.ok(has(0,0,C.ok,r=>r.index===21))
assert.ok(has(0,0,C.invalidAuthorization,r=>r.index===22));assert.ok(has(0,0,C.invalidAuthorization,r=>r.index===23))
assert.equal(wire.length,104);assert.deepEqual(wire,envelope(permit1));assert.deepEqual(minWire,envelope(min));assert.deepEqual(highWire,envelope(high))
assert.ok(has(100,4,C.insufficient,r=>r.state.distinctInputLowerBound===3));assert.ok(has(100,4,C.ok,r=>r.permit===1&&r.state.supported))
assert.ok(has(101,5,C.ok,r=>r.state.origin==='authorized'&&r.state.distinctInputLowerBound===0&&!r.state.supported))
assert.ok(has(101,3,C.insufficient,r=>r.state.distinctInputLowerBound===3));assert.ok(has(101,3,C.pole,r=>r.state.supported&&r.state.failure===C.ok))
assert.ok(has(101,2,C.inconsistent,r=>r.state.distinctInputLowerBound===4&&!r.state.supported));assert.ok(has(101,7,C.ok,r=>r.state.origin==='local'&&r.state.generationFloor==='11'))
assert.ok(has(101,4,C.currentEvidence));assert.ok(has(101,4,C.candidateMismatch));assert.ok(has(101,4,C.ok,r=>r.permit===9&&r.state.origin==='local'))
assert.ok(has(102,2,C.inconsistent,r=>r.state.origin==='authorized'&&r.state.distinctInputLowerBound===3))
assert.ok(has(102,2,C.inconsistent,r=>r.state.origin==='local'&&r.state.distinctInputLowerBound===3))
assert.ok(has(103,5,C.currentEvidence));assert.ok(has(103,5,C.staleGeneration))
assert.ok(has(105,3,C.overflow,r=>r.state.supported&&r.state.failure===C.ok));assert.ok(has(105,2,C.overflow,r=>!r.state.supported&&r.state.distinctInputLowerBound===4))
assert.ok(has(105,2,C.invalidCoordinate,r=>r.state.failure===C.ok&&r.state.distinctInputLowerBound===0))
assert.ok(has(105,2,C.invalidCoordinate,r=>r.state.supported&&r.state.distinctInputLowerBound===4&&r.state.failure===C.ok&&r.input[0]===String(MIN)&&r.output[1]==='0'))
assert.ok(has(105,2,C.invalidCoordinate,r=>r.state.supported&&r.state.distinctInputLowerBound===4&&r.state.failure===C.ok&&r.input[1]==='0'&&r.output[0]===String(MIN)))
assert.ok(has(107,3,C.ok,r=>r.value[0]===String(MIN)));assert.ok(has(107,2,C.overflow,r=>r.state.distinctInputLowerBound===4))
assert.ok(has(108,3,C.pole,r=>r.input[0]==='3'&&r.state.origin==='local'));assert.ok(has(109,3,C.pole,r=>r.input[0]==='2'&&r.state.origin==='local'))
assert.ok(has(111,7,C.ok,r=>r.returnedGeneration===String(U64)));assert.ok(has(111,5,C.staleGeneration,r=>r.state.generationFloor===String(U64)))
assert.deepEqual(operationCounts,{0:28,1:14,2:80,3:38,4:18,5:43,6:6,7:14})
assert.equal(records.length,241);assert.equal(expected.length,12054)

const [nativePath,wasmPath]=process.argv.slice(2)
assert.ok(nativePath&&wasmPath,'usage: node verify.mjs native.json fixture.wasm')
const native=JSON.parse(readFileSync(nativePath,'utf8'))
assert.deepEqual(native.words,expected,'native receipts differ from independent exact authorization/BigInt state oracle')
const {instance}=await WebAssembly.instantiate(readFileSync(wasmPath),{});const exports=instance.exports
assert.equal(exports.fixture_word_count()>>>0,expected.length)
const wasm=Array.from({length:expected.length},(_,index)=>exports.fixture_word(index)>>>0)
const wasmSizes=Array.from({length:2},(_,index)=>exports.fixture_size(index)>>>0)
assert.equal(exports.fixture_word(expected.length)>>>0,0xffffffff);assert.deepEqual(wasm,expected);assert.deepEqual(wasm,native.words)
for(const sizes of [native.sizes,wasmSizes]){assert.equal(sizes.length,2);assert.ok(sizes.every(x=>Number.isInteger(x)&&x>0));assert.ok(sizes[0]>=96&&sizes[1]>sizes[0])}
console.log(JSON.stringify({status:'pass',independentUnboundedDeterminant:true,independentHomogeneousLocalFit:true,independentCurrentStateAndCanonicalEnvelope:true,
    exactNativeWasmParity:true,recordCount:records.length,wordCount:expected.length,operationCounts,statusCounts,statusCodes:C,envelopeBytes:wire.length,
    nativeSizes:native.sizes,wasmSizes,sizeFields:['candidate_permit','transfer_instance'],records,native:native.words,wasm},null,2))
