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
    let pockets=sea_noise(q,vec2f(639.));
    let eddies=sea_noise(q,vec2f(4260.));
    var flecks=eddies;
    if(detail>0.){
        flecks=mix(eddies,sea_noise(q.yx+eddies*.95,vec2f(24740.)),.56*detail);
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
    let wash=water*(.04+.24*froth+.55*lace)*(1.-smoothstep(-1.,6.,d));
    var foam=max(wash,breaking*smoothstep(-2.,3.,d));
    let near_break=1.-smoothstep(18.,36.,d);
    if(pixel<.82 && (f.epic>0. || near_break>0.)){
        let swirl=q+vec2f(eddies,pockets)*2.7;
        let film=abs(sea_noise(swirl,vec2f(15073.))-sea_noise(swirl.yx+.086*tide,vec2f(30474.)));
        let bubbles=1.-smoothstep(.02,.105,film);
        let spindrift=(.43*bubbles+.24*flecks)*tail*wave.energy*smoothstep(-1.,1.,d);
        let coverage=select(near_break,1.,f.epic>0.);
        foam=mix(foam,foam*(.46+.7*bubbles+.29*flecks)+spindrift,coverage*(1.-smoothstep(.08,.82,pixel)));
        if(pixel<.23 && near_break>0.){
            let pores=sea_noise(swirl+flecks*.31,vec2f(86016.));
            let holes=smoothstep(.31,.72,pores+.16*(eddies-.5));
            foam*=1.+(.27-.87*holes)*(1.-smoothstep(.04,.23,pixel))*near_break;
        }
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

struct Swell {
    offset:vec3f,
    state:vec3f,
}

fn swell_surface(p:vec2f,anchor:vec2f)->Swell{
    let range=max(length(vec3f(p.x,0.,p.y)-f.eye.xyz),distance(p,anchor));
    let fade=1.-smoothstep(116.,208.,range);
    if(fade<=0.){return Swell();}
    let bed=textureSampleLevel(relief,linear_repeat,p/period+.50048828125,0.);
    let d=bed.b*255.-96.+2.*subsidence(p);
    if(d<=0.){return Swell();}
    const kx=vec4f(286.,243.,908.,-723.)*(6.2831853/period);
    const kz=vec4f(103.,-572.,474.,1508.)*(6.2831853/period);
    const k=sqrt(kx*kx+kz*kz);
    let phase=kx*p.x+kz*p.y-sqrt(9.81*k)*f.eye.w;
    let wind=smoothstep(4.,21.,f.storm.y);
    let detail=1.-smoothstep(45.,92.,range);
    let strength=fade*smoothstep(3.,42.,d)*(1.+.5*wind);
    let amplitude=vec4f(.87,.62,.37*detail,.24*detail)*strength;
    let rise=amplitude*cos(phase);
    let fall=amplitude*sin(phase);
    let drift=fall/k;
    let offset=-vec2f(dot(kx,drift),dot(kz,drift));
    let bend=rise/k;
    let xx=1.-dot(bend,kx*kx);
    let zz=1.-dot(bend,kz*kz);
    let shear=dot(bend,kx*kz);
    let area=xx*zz-shear*shear;
    let gradient=vec2f(dot(kx,fall),dot(kz,fall));
    var slope=(vec2f(zz,xx)*gradient+shear*gradient.yx)/max(.2,area);
    let froth=smoothstep(.28,.52,1.-area)*(.6+.4*wind);
    var height=dot(rise,vec4f(1.));
    if(range<54.){
        const x=vec2f(2031.,3297.)*(6.2831853/period);
        const z=vec2f(-1437.,1030.)*(6.2831853/period);
        let angle=x*p.x+z*p.y-sqrt(9.81*sqrt(x*x+z*z))*f.eye.w;
        let chop=vec2f(.145,.085)*strength*(1.-smoothstep(22.,54.,range));
        height+=dot(chop,cos(angle));
        let tilt=chop*sin(angle);
        slope+=vec2f(dot(x,tilt),dot(z,tilt));
    }
    if(d<125.){
        let wave=shore_wave(p,d);
        height+=fade*bed.a*wave.energy*smoothstep(0.,12.,d)*(.67*cos(wave.phase)+.16*cos(2.*wave.phase));
    }
    return Swell(vec3f(offset.x,height,offset.y),vec3f(slope,froth));
}
