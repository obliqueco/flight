fn raindrop(cell:vec2i,fine:bool,lead:f32)->vec4f{
    let mask=select(32767u,65535u,fine);
    let key=vec2u(cell)&vec2u(mask);
    let tag=(key.x*1597334677u)^(key.y*3812015801u);
    let phase=f32((tag^(tag>>16u))&65535u)/65536.;
    let clock=f.eye.w*select(2.,3.25,fine)+phase;
    let cycle=floor(clock+lead);
    let tick=(u32(cycle)+select(0u,317u,fine))&65535u;
    let code=tag^(tick*2798796415u);
    var bits=code*vec3u(2246822519,3266489917,668265263);
    bits=(bits^(bits>>vec3u(16)))*2246822519u;
    let seed=vec3f(bits^(bits>>vec3u(13)))*(1./4294967296.);
    return vec4f(.025+.95*seed.xy,clock-cycle,seed.z);
}

fn drop_energy(seed:f32,rain:f32)->f32{
    return smoothstep(.94*seed,.94*seed+.06,rain)*(.76+.62*fract(seed*31.));
}

fn wavelets(q:vec2f,bend:f32,stretch:f32,rain:f32,fine:bool)->vec3f{
    let cell=floor(q-.5);
    let local=clamp(q-cell,vec2f(.5),vec2f(1.5));
    var sum=vec3f(0.);
    for(var i=0;i<4;i++){
        let offset=vec2i(i&1,i>>1);
        let hit=raindrop(vec2i(cell)+offset,fine,0.);
        let delta=local-vec2f(offset)-hit.xy;
        let d=vec2f(delta.x,stretch*delta.y+bend*delta.x);
        let square=dot(d,d);
        if(square>=.25 || hit.w*.94>=rain){continue;}
        let r=sqrt(square+.000002);
        let age=hit.z;
        let size=fract(hit.w*31.);
        let radius=.017+age*(.475+.11*size+.105*(1.-age));
        let width=.036+.017*size+.027*age;
        if(abs(r-radius)>3.677*width){continue;}
        let x=(r-radius)/width;
        let packet=1.-.074*x*x;
        let envelope=packet*packet*(1.-smoothstep(.39,.5,r))*(1.-smoothstep(.39,1.,age));
        let energy=drop_energy(hit.w,rain)*smoothstep(0.,.035,age);
        let tilt=sin((3.05-.145*x)*x-.72*age)*envelope*energy/(1.12+2.49*age);
        let tip=max(0.,1.-r*17.)*max(0.,1.-age*7.);
        sum+=vec3f(d*(tilt/r),tip*energy);
    }
    return sum;
}

fn rain_waves(p:vec2f,bend:f32,stretch:f32,rain:f32,pixel:f32)->vec3f{
    let broad=wavelets(p*2.,bend,stretch,rain,false);
    var sum=broad*vec3f(.321,.321,1.);
    if(pixel<.032){
        let fine=wavelets(p*4.,bend,stretch,rain,true);
        sum+=fine*vec3f(.193,.193,.54)*(1.-smoothstep(.004,.032,pixel));
    }
    return sum*(1.-smoothstep(.009,.065,pixel));
}

fn rainfall(p:vec2f,basin:Waterway,pixel:f32,cover:f32)->vec3f{
    let rain=cover*f.front.y;
    if(rain<=.001 || pixel>=.065){return vec3f(0.);}
    var wave=vec3f(0.);
    if(basin.stream<1.){
        wave=rain_waves(p,0.,1.,rain,pixel)*(1.-basin.stream);
    }
    if(basin.stream>0.){
        let q=channel_uv(p,basin)*vec2f(1.,.625);
        wave+=rain_waves(q,basin.bend,1.6,rain,pixel)*basin.stream;
    }
    return wave;
}

fn puddle_ripples(p:vec2f,footprint:f32,rain:f32)->vec2f{
    return rainfall(p,Waterway(1.,0.,0.,0.),footprint,rain).xy;
}

struct RainContact {
    @builtin(position) pos:vec4f,
    @location(0) uv:vec2f,
    @location(1) @interpolate(flat) pulse:vec3f,
}

@vertex fn rain_contact_bounds(@builtin(vertex_index) i:u32,@builtin(instance_index) id:u32)->RainContact{
    let hidden=RainContact(vec4f(-2.,-2.,0.,1.),vec2f(0.),vec3f(0.));
    let stream=id>=1024u;
    let eye=f.eye.xz;
    var centre=eye;
    if(stream){
        let basin=waterway(eye);
        if(basin.stream<=0.){return hidden;}
        centre=channel_uv(eye,basin)*vec2f(1.,.625);
    }
    let cell=vec2i(floor(centre*2.))+vec2i(i32(id&31u),i32((id>>5u)&31u))-16;
    let hit=raindrop(cell,false,.205);
    let t=hit.z*.5;
    if(t>.094){return hidden;}
    var p=(vec2f(cell)+hit.xy)*.5;
    if(stream){
        p.x+=2.1*(f.eye.w-min(0.,t));
        p.y=p.y*1.6+3080.+channel_offset(p.x);
    }
    let dist=length(eye-p);
    if(dist>=7.45){return hidden;}
    if(dot(p-eye,f.look.xz)+max(-f.eye.y*f.look.y,0.)< -2.8){return hidden;}
    let share=waterway(p).stream;
    let rain=rain_field(p-f.drift)*f.front.y;
    let strength=drop_energy(hit.w,rain)*select(1.-share,share,stream)*(1.-smoothstep(4.8,7.45,dist));
    if(strength<.012){return hidden;}
    let depth=textureSampleLevel(relief,linear_repeat,p/period+.50048828125,0.).r*127.5-24.+subsidence(p);
    if(depth< -1.5){return hidden;}
    let level=disturbed_level(p);
    if(level+depth<.012){return hidden;}
    let uv=corner(i);
    let centre3=vec3f(p.x,level,p.y);
    let range=length(centre3-f.eye.xyz);
    let right=normalize(f.right.xyz);
    let size=.58+.53*fract(hit.w*31.);
    var pos=centre3;
    var alpha=strength*smoothstep(.17,.55,range)*(1.-smoothstep(7.,12.,range));
    if(t<0.){
        let speed=vec3f(f.front.z*.58,-9.,f.front.w*.58);
        pos+=speed*(t+uv.y*.0028)+right*(uv.x*max(.001,.00061*range));
        alpha*=.27*smoothstep(-.102,-.061,t);
    }else{
        let age=t/.094;
        let crown=sin(3.14159265*age);
        let extent=vec2f(.009+.021*age,.005+.014*crown)*size;
        let lean=vec3f(f.front.z,0.,f.front.w)*(.13*t)+right*((hit.w-.5)*.007);
        pos+=right*extent.x*uv.x+vec3f(0.,.002+(1.+uv.y)*extent.y,0.)+lean*(uv.y+1.);
        alpha*=crown*.59;
    }
    return RainContact(f.vp*vec4f(pos,1.),uv,vec3f(t,alpha,hit.w));
}

@fragment fn rain_contact(v:RainContact)->@location(0) vec4f{
    let uv=v.uv;
    let age=v.pulse.x/.094;
    var mask=(1.-uv.x*uv.x)*(1.-uv.y*uv.y);
    if(age>=0.){
        let seed=v.pulse.z;
        let bead=uv-vec2f(.31*(seed-.5),.69-1.4*age);
        let jet=1.-smoothstep(.001,.083,dot(bead,bead));
        let sheet=vec2f(uv.x*(1.+.75*uv.y),uv.y+.57);
        let rim=1.-smoothstep(.023,.135,abs(dot(sheet,sheet)-.14));
        let shards=sin(uv.x*12.+uv.y*7.+seed*67.)*.5+.5;
        mask=jet+.78*rim*(.15+.85*shards)*(1.-age);
    }
    let light=.54*skylight(0.)+.71*f.light.rgb*(1.-.67*gloom(0.));
    return vec4f(light,saturate(mask*v.pulse.y));
}
