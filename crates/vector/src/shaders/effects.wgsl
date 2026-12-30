struct ExhaustRay {
    @builtin(position) pos:vec4f,
    @location(0) ray:vec3f,
    @location(1) @interpolate(flat) origin:vec4f,
    @location(2) @interpolate(flat) instance:u32,
}

@vertex fn plume_bounds(@builtin(vertex_index) vertex:u32,@builtin(instance_index) id:u32)->ExhaustRay {
    let rocket=id>=2u && id<6u;
    var model=f.model;
    var jet=vec3f(2.08*f32(id%2u)-1.04,0.,6.97);
    if(id<2u && engine_output(id==1u)==0.){
        return ExhaustRay(vec4f(0,0,2,1),vec3f(0),vec4f(0),id);
    }
    if(id>=6u){
        model=f.scene.fighters[(id-6u)/2u];
        if(model[3].w==0. || distance(model[3].xyz,f.eye.xyz)>7400.){
            return ExhaustRay(vec4f(0,0,2,1),vec3f(0),vec4f(0),id);
        }
        model[0].w=0.;
        model[1].w=0.;
    }
    if(rocket){
        model=f.scene.rockets[id-2u];
        jet=vec3f(0,0,1.9);
        if(f.scene.motors[id-2u]==0. || distance(model[3].xyz,f.eye.xyz)>480.){
            return ExhaustRay(vec4f(0,0,2,1),vec3f(0),vec4f(0),id);
        }
    }
    let a=f.vp*model*vec4f(jet,1.);
    let b=f.vp*model*vec4f(jet+vec3f(0,0,select(14.,8.,rocket)),1.);
    if(max(a.w,b.w)<=0.){return ExhaustRay(vec4f(0,0,2,1),vec3f(0),vec4f(0),id);}
    let extent=select(2.35,.84,rocket)/vec2f(length(f.right.xyz),length(f.up.xyz));
    let lo=min((a.xy-extent)/a.w,(b.xy-extent)/b.w);
    let hi=max((a.xy+extent)/a.w,(b.xy+extent)/b.w);
    let uv=mix(lo,hi,.5+.5*corner(vertex));
    let world=f.look.xyz+f.right.xyz*uv.x+f.up.xyz*uv.y;
    let inverse=transpose(mat3x3f(model[0].xyz,model[1].xyz,model[2].xyz));
    return ExhaustRay(vec4f(uv,0.,1.),inverse*world,vec4f(inverse*(f.eye.xyz-model[3].xyz)-jet,select(jet.x,f32(id),rocket)),id);
}

struct ExhaustSample {
    @location(0) color:vec4f,
    @builtin(frag_depth) depth:f32,
}

fn rocket_flame(o:vec3f,d:vec3f,near:f32,far:f32,offset:f32,index:u32)->ExhaustSample {
    let power=f.scene.motors[index];
    let time=f.eye.w+f32(index)*.56;
    let reach=(2.05+4.45*power)*(1.+.043*sin(time*103.));
    let step=(far-near)/24.;
    var light=vec3f(0);
    var heat=0.;
    for(var i=0;i<24;i++){
        let p=o+d*(near+(f32(i)+offset)*step);
        let s=max(0.,p.z);
        let u=s/reach;
        let flow=vec3f(p.xy*.39,s*.087-time*1.85);
        let eddy=textureSampleLevel(shapes,linear_repeat,flow,0.).rgb-.5;
        let turbulence=textureSampleLevel(shapes,linear_repeat,flow*2.91+eddy.gbr*.1,0.).g-.5;
        let r=length(p.xy+eddy.rb*(.005+.19*u));
        heat+=step*(1.-smoothstep(.05,.24+s*.075,r))*(1.-smoothstep(3.,8.,s));
        if(u>1.){continue;}
        let wave=cos(8.1*s/(1.+.065*s)+.28*sin(time*55.));
        let width=.112+.052*s+.03*wave+(.16*eddy.g+.09*turbulence)*u;
        let q=r/max(width,.03);
        let cells=pow(saturate(.48-.52*wave),3.);
        let spike=exp(-3.6*q*q)*(1.15+1.85*cells)*exp(-3.8*u);
        let sheath=exp(-.86*q*q)*(1.-smoothstep(.18,1.,u+.19*eddy.r));
        let gas=mix(vec3f(.3,.48,1.65),vec3f(2.65,.38,.028),smoothstep(.04,.4,u));
        light+=step*(spike*vec3f(9.,5.8,3.2)+gas*sheath)*max(0.,1.+.58*turbulence+.33*eddy.r);
    }
    let clip=f.vp*f.scene.rockets[index]*vec4f(o+d*near+vec3f(0,0,1.9),1.);
    return ExhaustSample(vec4f(light*sqrt(power),.47*min(1.,heat)/(1.+light.r)),clip.z/clip.w);
}

@fragment fn plume(v:ExhaustRay)->ExhaustSample {
    let d=normalize(v.ray);
    let o=v.origin.xyz;
    let a=max(.000001,dot(d.xy,d.xy));
    let b=dot(o.xy,d.xy);
    let rocket=v.origin.w>=2.;
    let disc=b*b-a*(dot(o.xy,o.xy)-select(4.84,.64,rocket));
    if(disc<=0.){discard;}
    let z=(vec2f(0.,select(14.,8.,rocket))-o.z)/select(d.z,.00001,abs(d.z)<.00001);
    let near=max(0.,max(min(z.x,z.y),(-b-sqrt(disc))/a));
    let far=min(max(z.x,z.y),(-b+sqrt(disc))/a);
    if(far<=near){discard;}
    let offset=.35+.30*hash(floor(v.pos.xy));
    if(rocket){
        return rocket_flame(o,d,near,far,offset,u32(v.origin.w)-2u);
    }
    let uv=v.pos.xy/vec2f(f.right.w,f.up.w);
    var model=f.model;
    let output=engine_output(v.instance==1u);
    var burn=augmentation()*output;
    var spool=smoothstep(.47,1.,f.scene.engine.x)*output;
    var opening=aperture();
    if(v.instance>=6u){
        let index=(v.instance-6u)/2u;
        model=f.scene.fighters[index];
        let power=select(model[1].w,1.,index>=3u);
        burn=smoothstep(.52,.94,power);
        spool=smoothstep(.1,.75,power);
        opening=mix(.78,1.06,burn);
        model[0].w=0.;
        model[1].w=0.;
    }
    let expansion=1.-saturate(f.scene.engine.z);
    let reach=.96+burn*(5.1+expansion*1.8);
    let throat=.45*opening;
    let phase=f.eye.w+v.origin.w*7.31;
    let delta=(far-near)/22.;
    var radiance=vec3f(0.);
    var haze=0.;
    for(var i=0;i<22;i++){
        let p=o+d*(near+(f32(i)+offset)*delta);
        let s=max(0.,p.z);
        let radius=length(p.xy);
        let heat_width=.57+s*.078;
        let heat=1.-smoothstep(heat_width*.22,heat_width*1.33,radius);
        haze+=heat*(1.-smoothstep(2.,14.,s))*smoothstep(.2,2.,s)*delta;
        if(s>reach){continue;}
        let t=s/reach;
        if(radius>.95){continue;}
        let flow=vec3f(p.xy*.23,s*.032)+phase*vec3f(.061,-.043,-.57);
        let eddy=textureSampleLevel(shapes,linear_repeat,flow,0.).rgb-.5;
        let fine=textureSampleLevel(shapes,linear_repeat,flow.yxz*2.37+eddy*.045+phase*vec3f(-.18,.09,.29),0.).r-.5;
        let r=length(p.xy+eddy.rb*(.012+.13*t));
        let width=throat*(1.-.32*t)+(eddy.g+.4*fine)*(.012+.12*t);
        let core=1.-smoothstep(.08,width+.07+.14*t,r);
        let envelope=exp(-2.45*t)*(1.-smoothstep(.48,1.,t));
        let rim=1.-smoothstep(0.,.09+.15*t,abs(r-width*.88));
        let igniter=vec3f(1.,.165,.021)*(.016+.21*spool)*core*exp(-s*3.);
        let blue=vec3f(.05,.064,.155)*rim*(1.-t);
        let flame=mix(vec3f(2.4,.65,.13),vec3f(.62,.18,.105),sqrt(t));
        let compression=abs(s/(1.+.32*expansion)-1.26);
        let shock=1.-smoothstep(.04,.48,compression+1.65*r);
        let fire=burn*envelope*(flame*core+blue+vec3f(.72,.39,.19)*shock)*(1.+.13*eddy.b+.07*fine);
        radiance+=(igniter+fire)*delta;
    }
    let transmittance=medium(uv,near).a;
    let distortion=(.08+.26*spool+.21*burn)*min(1.4,haze)/(1.+1.45*radiance.r);
    let clip=f.vp*model*vec4f(o+d*near+vec3f(v.origin.w,0.,6.97),1.);
    return ExhaustSample(vec4f(radiance,distortion)*transmittance,clip.z/clip.w);
}

struct WakeVertex {
    @builtin(position) pos:vec4f,
    @location(0) local:vec2f,
    @location(1) optics:vec4f,
    @location(2) light:vec3f,
}

@vertex fn billboard(@builtin(vertex_index) i:u32,@location(0) point:vec4f,
                     @location(1) axis:vec4f,@location(2) info:vec4f)->WakeVertex {
    let p=f.model[3].xyz+point.xyz;
    let twist=(f.eye.w-info.y)*17.+sign(info.x)*1.7;
    let roll=vec3f(sin(twist+.7*info.y),cos(twist*.48+info.y),sin(twist*.71));
    let center=p+roll*point.w*(.06+.20*smoothstep(.1,3.,info.y));
    let ray=normalize(center-f.eye.xyz);
    let projected=axis.xyz-ray*dot(ray,axis.xyz);
    let along=normalize(projected+.00001*f.up.xyz);
    let across=cross(ray,along);
    let uv=corner(i);
    let half_length=sqrt(dot(projected,projected)+point.w*point.w);
    let offset=half_length*uv.x*along+point.w*uv.y*across;
    let clip=f.vp*vec4f(center+offset,1.);
    let depth=axis.w*min(3.8,length(axis.xyz)/half_length)*smoothstep(.6,3.,info.w/point.w);
    let sunlit=direct_light(center);
    let silver=.056*phase(dot(ray,f.key.xyz),.64);
    let light=vec3f(.26,.39,.6)*skylight(center.y)+vec3f(1.,.88,.74)*f.light.rgb*sunlit*(1.24+silver);
    return WakeVertex(clip,uv,vec4f(info.xyz,depth),light);
}

@fragment fn condensate(v:WakeVertex)->@location(0) vec4f {
    let r2=dot(v.local,v.local);
    if(r2>1.){discard;}
    let seed=v.optics.x;
    let age=v.optics.y;
    let ice=v.optics.z;
    let q=vec3f(v.local*vec2f(.085,.145),age*.023)+seed;
    let puff=textureSampleLevel(shapes,linear_repeat,q,0.);
    let detail=textureSampleLevel(shapes,linear_repeat,q*3.1,0.);
    let erosion=(puff.g-.5)*.84+(detail.b-.5)*.5;
    let density=exp(-2.9*r2)*(1.-smoothstep(.39,1.,r2+erosion));
    let tau=v.optics.w*density*max(0.,.65+.74*puff.b+ice*erosion);
    let uv=v.pos.xy/vec2f(f.right.w,f.up.w);
    let color=composite(v.light*(.55+.77*puff.r-.33*r2),uv,1./v.pos.w);
    return vec4f(color,1.-exp(-tau));
}
