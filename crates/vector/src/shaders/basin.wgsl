struct Waterway {
    ocean:f32,
    stream:f32,
    bend:f32,
    lateral:f32,
}

fn channel_offset(x:f32)->f32{
    return dot(sin(x*vec2f(.009,.021)),vec2f(76.,28.));
}

fn waterway(p:vec2f)->Waterway{
    let span=5.*period;
    let q=p+f.region-span*round((p+f.region)/span);
    let z=q.y-3080.;
    if(q.x< -1930. || q.x>180. || abs(z)>560.){return Waterway(1.,0.,0.,0.);}
    let lake=1.-smoothstep(1.04,1.48,length(vec2f(q.x+1120.,z)/vec2f(496.,332.)));
    let phase=q.x*vec2f(.009,.021);
    let lateral=z-channel_offset(q.x);
    let bend=dot(cos(phase),vec2f(.684,.588));
    let width=54.+12.*cos(q.x*.017);
    let channel=(1.-smoothstep(.99,2.35,abs(lateral)/width))*smoothstep(-1010.,-800.,q.x);
    let outlet=1.-smoothstep(-193.,122.,q.x);
    let ocean=1.-max(lake,channel*outlet)*(1.-tile_fade(p));
    let stream=smoothstep(-814.,-560.,q.x)*channel*outlet;
    return Waterway(ocean,stream,bend,lateral);
}

fn channel_uv(p:vec2f,basin:Waterway)->vec2f{
    return vec2f(p.x-2.1*f.eye.w,basin.lateral);
}

fn water_grid_point(grid:vec2f,outer:vec2f)->vec2f{
    let base=round(f.eye.xz)+grid+sign(grid)*((exp(.035*outer)-1.)/.035-outer);
    let close=1.-smoothstep(5.,32.,abs(f.eye.y));
    let local=base-f.eye.xz;
    let inner=vec2f(1.)-smoothstep(vec2f(7.),vec2f(31.5),abs(local));
    return base-.75*close*inner*local;
}

fn local_swell(p:vec2f)->Swell{
    let range=length(vec3f(p.x,0.,p.y)-f.eye.xyz);
    if(range>1400.){return Swell();}
    let basin=waterway(p);
    let exposure=mix(.075,1.,basin.ocean);
    let base=swell_surface(p);
    var wave=Swell(base.height*exposure,base.state*vec3f(exposure,exposure,basin.ocean));
    if(range>=610. || (range>=78. && f.scene.water_motion.z==0.)){return wave;}
    let depth=textureSampleLevel(relief,linear_repeat,p/period+.50048828125,0.).r*127.5-24.+subsidence(p);
    let wet=smoothstep(.04,1.7,depth);
    if(wet<=0.){return wave;}
    if(f.scene.water_motion.z>0.){
        let wake=pressure_fronts(p,range);
        wave.height+=wet*wake.x;
        wave.state+=wet*wake.yzw;
    }
    if(range>=78.){return wave;}
    let wind=smoothstep(1.,18.,f.storm.y);
    let strength=wet*(.36+.74*wind)*(.17+.83*basin.ocean+.21*basin.stream);
    let kx=vec4f(1121.,-2530.,3444.,-5840.)*(6.2831853/period);
    let kz=vec4f(1889.,2168.,4139.,-1996.)*(6.2831853/period);
    let k=sqrt(kx*kx+kz*kz);
    let phase=kx*p.x+kz*p.y-sqrt(9.81*k)*f.eye.w;
    let envelope=vec4f(1.)-smoothstep(vec4f(21.,11.,3.,2.),vec4f(78.,42.,12.,8.),vec4f(range));
    let amplitude=vec4f(.092,.053,.029,.018)*envelope*strength;
    let crest=cos(phase);
    let rise=amplitude*(crest+.12*(2.*crest*crest-1.));
    let pitch=amplitude*sin(phase)*(1.+.48*crest);
    wave.height+=dot(rise,vec4f(1.));
    wave.state+=vec3f(dot(kx,pitch),dot(kz,pitch),0.);
    if(basin.stream>0.){
        let speed=2.1;
        let riffle=vec2f(2.9,4.8)*(p.x-speed*f.eye.w)+vec2f(-1.36,2.5)*basin.lateral;
        let gain=wet*basin.stream*(1.-smoothstep(3.,13.,range));
        let a=vec2f(.013,.007)*gain;
        let s=a*sin(riffle);
        let across=dot(s,vec2f(-1.36,2.5));
        wave.height+=dot(a,cos(riffle));
        wave.state+=vec3f(dot(s,vec2f(2.9,4.8))-basin.bend*across,across,0.);
    }
    return wave;
}

fn disturbed_level(p:vec2f)->f32{
    var level=local_swell(p).height;
    if(f.water.z>0.){
        let width=f32(textureDimensions(water_read).x);
        let cell=p-f.water.xy;
        let edge=min(cell,width-1.-cell);
        let fade=f.water.z*smoothstep(4.,60.,min(edge.x,edge.y));
        if(fade>0.){
            level+=fade*textureSampleLevel(water_read,linear_repeat,(cell+.5)/width,0.).r;
        }
    }
    return level;
}
