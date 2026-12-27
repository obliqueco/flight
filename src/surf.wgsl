struct Breaker {
    phase:f32,
    energy:f32,
    runup:f32,
}

fn shore_wave(p:vec2f, offshore:f32)->Breaker {
    let q=p*(6.2831853/period);
    let time=f.eye.w;
    let bend=1.15*sin(dot(q,vec2f(18.,31.)))+.63*sin(dot(q,vec2f(-46.,26.)));
    let cycle=.99*time+bend+.55*sin(dot(q,vec2f(102.,73.))-.35*time);
    let cross_sea=sin(dot(q,vec2f(-57.,119.))+.37*time+offshore*.076);
    let group=.65+.23*sin(.29*time+dot(q,vec2f(32.,-53.)))+.2*cross_sea;
    let phase=cycle+offshore*(.258-.00079*offshore);
    let energy=group*(1.-smoothstep(12.,97.,offshore));
    let wash=saturate(.18+.82*cos(cycle-1.42));
    return Breaker(phase+.73*cross_sea,energy,1.3+wash*(6.+8.*group));
}

fn whitewater(p:vec2f,d:f32,wave:Breaker,pixel:f32)->vec2f {
    let tide=f.eye.w;
    let q=p+vec2f(.43,-.67)*tide;
    let detail=1.-smoothstep(.4,3.4,pixel);
    let pockets=noise(q*.039);
    let eddies=noise(q*.26);
    var flecks=eddies;
    if(detail>0.){
        flecks=mix(eddies,noise((q.yx+eddies*.95)*1.51),.56*detail);
    }
    let ragged=(eddies-.5)*2.2+(flecks-.5)*1.4+(pockets-.5)*4.6;
    let curl=wave.phase+ragged*.35;
    let lip=smoothstep(.89,.996,cos(curl));
    let tail=smoothstep(-.62,1.,cos(curl-1.14));
    let cells=1.-abs(2.*flecks-1.);
    let froth=smoothstep(.55,.96,cells+.23*tail+.29*(eddies-.5));
    let breaking=(.67*lip+.58*tail*froth)*smoothstep(.28,.86,wave.energy+.65*(pockets-.5));
    let edge=d+wave.runup+ragged;
    let water=smoothstep(-.43,.33,edge);
    let lace=1.-smoothstep(.15,1.6+.7*flecks,abs(edge-.44));
    let wash=water*(.06+.36*froth+.62*lace)*(1.-smoothstep(-1.,6.,d));
    var foam=max(wash,breaking*smoothstep(-2.,3.,d));
    if(f.epic>0. && detail>0.){
        let swirl=q+vec2f(eddies,pockets)*2.7;
        let film=abs(noise(swirl*.92)-noise(swirl.yx*1.86+.16*tide));
        let bubbles=1.-smoothstep(.016,.091,film);
        let spindrift=(.43*bubbles+.24*flecks)*tail*wave.energy*smoothstep(-1.,1.,d);
        foam=mix(foam,foam*(.61+.73*bubbles)+spindrift,detail);
    }
    let filtered=mix(foam,.15*wave.energy*smoothstep(-4.,1.,d),smoothstep(2.,7.,pixel));
    return vec2f(saturate(filtered),water);
}

fn surf_light(light:f32)->vec3f{
    return vec3f(.78,.95,1.06)*.37*skylight(0.)+vec3f(.85,.82,.72)*light*f.light.rgb;
}

fn shore_normal(uv:vec2f,shore:f32)->vec2f{
    let offset=vec2f(8./period,0.);
    let next=vec2f(textureSampleLevel(relief,linear_repeat,uv+offset,0.).b,
                   textureSampleLevel(relief,linear_repeat,uv+offset.yx,0.).b);
    return clamp((next-shore)*(255./8.),vec2f(-1.),vec2f(1.));
}

fn swell_surface(p:vec2f,anchor:vec2f)->vec3f{
    let range=max(length(vec3f(p.x,0.,p.y)-f.eye.xyz),distance(p,anchor));
    let fade=1.-smoothstep(116.,276.,range);
    if(fade<=0.){return vec3f(0.);}
    let bed=textureSampleLevel(relief,linear_repeat,p/period+.50048828125,0.);
    let d=bed.b*255.-96.;
    if(d<=0.){return vec3f(0.);}
    let k=vec2f(286.,103.)*(6.2831853/period);
    let l=vec2f(-148.,462.)*(6.2831853/period);
    let phase=vec2f(dot(k,p),dot(l,p))-vec2f(1.069,1.35)*f.eye.w;
    let rise=vec2f(.42,.21)*smoothstep(9.,74.,d)*(1.+.71*smoothstep(5.,21.,f.storm.y));
    let gradient=rise*(sin(phase)+.28*sin(2.*phase));
    var height=dot(rise,cos(phase)+.14*cos(2.*phase));
    if(d<125.){
        let wave=shore_wave(p,d);
        height+=bed.a*wave.energy*smoothstep(0.,12.,d)*(.67*cos(wave.phase)+.16*cos(2.*wave.phase));
    }
    return vec3f(height,gradient.x*k+gradient.y*l)*fade;
}
