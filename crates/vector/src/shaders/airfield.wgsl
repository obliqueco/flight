fn stripe(distance_to_line:f32,half_width:f32,aa:f32)->f32{
    return (1.-smoothstep(half_width-aa,half_width+aa,abs(distance_to_line)))*min(1.,half_width/aa);
}

fn runway_number(p:vec2f,north:bool,aa:f32)->f32{
    let x=select(p.x,-p.x,north);
    let q=vec2f(abs(x)-5.,p.y);
    let vertical=stripe(abs(q.x)-3.,.66,aa)*stripe(q.y,8.,aa);
    let horizontal=stripe(q.x,3.65,aa)*stripe(min(abs(q.y),abs(abs(q.y)-8.)),.85,aa);
    if(north && x<0.){return stripe(q.x,.78,aa)*stripe(q.y,8.8,aa);}
    let missing=!north && ((x<0. && q.x<0.) || (x>=0. && q.x>0. && q.y>0.));
    return max(horizontal,select(vertical,0.,missing));
}

// After dark the lamps bloom, so they lead a pilot in from far out.
fn runway_lamp(d:f32,size:f32,aa:f32)->f32{
    let wide=.3+2.*aa*aa;
    let glow=.35*exp(-.7*d)+2.2*exp(-d*d/wide)*max(.25,.3/wide);
    return stripe(d,size,aa)*(1.+3.*f.light.w)+f.light.w*glow;
}

fn apron_distance(point:vec2f)->f32{
    let p=vec2f(point.x,abs(point.y));
    let q=abs(p-vec2f(154.,1750.))-vec2f(29.,190.);
    let pad=length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-16.;
    let taper=(p.x-174.+abs(p.y-1750.)-166.)*.707;
    return -fillet(-pad,-taper,32.);
}

fn service_lane(p:vec2f)->f32{
    let z=abs(p.y);
    let x=165.+15.*sin(z*.004)+6.*sin(z*.009);
    return max(abs(p.x-x)-3.2,z-1640.);
}

fn yard_shadow(p:vec2f,center:vec2f,half_size:vec2f,height:f32)->f32{
    let ray=f.key.xz*height/max(.09,f.key.y);
    let q=p-center;
    let side=vec2f(-ray.y,ray.x)/max(.001,length(ray));
    let delta=abs(q+.5*ray)-half_size-.5*abs(ray);
    let flank=abs(dot(q,side))-dot(half_size,abs(side));
    let width=.11+.055*length(max(abs(q)-half_size,vec2f(0.)));
    return 1.-smoothstep(-width,width,max(flank,max(delta.x,delta.y)));
}

fn yard_contact(p:vec2f)->f32{
    if(abs(p.x-194.)>30. || abs(abs(p.y)-1750.)>53.){return 1.;}
    let row=1750.*sign(p.y);
    let wall=length(max(abs(p-vec2f(199.,row))-vec2f(19.,29.),vec2f(0.)));
    let office=length(max(abs(p-vec2f(201.,row+36.))-vec2f(13.,7.),vec2f(0.)));
    let truck=vec2f(abs(p.x-173.)-3.,p.y-1797.*sign(p.y)+.1);
    let tyre=length((abs(truck)-vec2f(1.03,2.))*vec2f(1.35,1.));
    let chassis=length(max(abs(truck)-vec2f(.74,2.45),vec2f(0.)));
    return (.42+.58*smoothstep(0.,1.65,min(wall,office)))*
        (.58+.42*smoothstep(0.,1.1,chassis))*(.22+.78*smoothstep(.1,.65,tyre));
}

fn airfield_shadow(p:vec2f)->f32{
    let z=sign(p.y);
    if(abs(p.x-53.)<21.){
        let station=select(select(68.,635.,abs(p.y)>350.),select(1240.,1940.,abs(p.y)>1590.),abs(p.y)>940.);
        if(abs(abs(p.y)-station)<21.){
            let sign_base=vec2f(53.,station*z)-.53*f.key.xz/max(.09,f.key.y);
            return 1.-.88*yard_shadow(p,sign_base,vec2f(1.6,.12),.98);
        }
    }
    let reach=f.key.xz/max(.09,f.key.y);
    if(all(abs(p-vec2f(-78.,1600.*z)+4.*reach)<6.+4.*abs(reach))){
        let base=vec2f(-78.,1600.*z);
        let pole=yard_shadow(p,base,vec2f(.09),8.);
        let tip=p-base+8.*f.key.xz/max(.09,f.key.y);
        let wind=normalize(f.front.zw+vec2f(.001,0.));
        let t=clamp(dot(tip,wind),0.,4.4);
        let sock=1.-smoothstep(.12,.82,length(tip-wind*t)+t*.065);
        return 1.-.8*max(pole,sock);
    }
    if(any(abs(p-vec2f(194.,1750.*z)+6.5*reach)>vec2f(31.,54.)+6.5*abs(reach))){return 1.;}
    let hangar=yard_shadow(p,vec2f(199.,1750.*z),vec2f(19.,29.),13.);
    let office=yard_shadow(p,vec2f(201.,1750.*z+36.),vec2f(13.,7.),4.9);
    let vans=max(yard_shadow(p,vec2f(170.,1797.*z),vec2f(1.25,3.2),2.55),
                 yard_shadow(p,vec2f(176.,1797.*z),vec2f(1.25,3.2),2.55));
    return 1.-.96*max(max(office,hangar),vans);
}

fn turnout(p:vec2f)->vec2f{
    let z=abs(p.y);
    let t=saturate((z-select(685.,845.,p.y>0.))/236.);
    let ramp=(p.x-122.*t*t*(3.-2.*t))*inverseSqrt(1.+pow(732./236.*t*(1.-t),2.));
    let bend=length(vec2f(max(0.,abs(p.x-61.)-19.),max(0.,z-2000.)))-42.;
    return vec2f(ramp,bend);
}

fn fillet(a:f32,b:f32,r:f32)->f32{
    let overlap=max(r-abs(a-b),0.);
    return min(a,b)-.25*overlap*overlap/r;
}

const runway_half_width=43.;

fn pavement_distance(p:vec2f)->f32{
    let z=abs(p.y);
    let route=turnout(p);
    let taxi=select(abs(p.x-122.),abs(route.y),z>=2000.)-13.;
    let apron=apron_distance(p);
    let ramp=max(abs(route.x)-12.,max(abs(p.x-61.)-52.,abs(z-875.)-250.));
    let crossing=max(abs(p.x-61.)-61.,z-13.);
    let strip=-fillet(runway_half_width-abs(p.x),f.scene.field.y+76.-z,30.);
    let link=min(crossing,ramp);
    let spine=fillet(taxi,apron,26.);
    let joined=fillet(strip,spine,36.*smoothstep(1940.,1990.,z)+1.);
    return min(fillet(joined,link,24.),service_lane(p));
}

fn pavement_coverage(p:vec2f,verge:f32,px:vec2f,py:vec2f,footprint:f32)->f32{
    let aa=clamp(.48*footprint,.12,2.5);
    let local=1.-smoothstep(-aa,aa,verge);
    if(footprint<=3.){return local;}
    let axis=select(px,py,dot(px,px)<dot(py,py))*min(.5,60./footprint);
    let ends=vec2f(pavement_distance(p-axis),pavement_distance(p+axis));
    let slope=abs(ends-verge);
    let width=clamp(2.*max(slope.x,slope.y),aa,60.);
    let coverage=1.-smoothstep(vec3f(-width),vec3f(width),vec3f(ends,verge));
    return mix(local,dot(coverage,vec3f(.25,.25,.5)),smoothstep(3.,8.,footprint));
}

fn wet_pavement(color:vec3f,view:vec3f,footprint:f32,paved:f32,water:f32)->vec3f{
    let damp=color*mix(vec3f(1.),vec3f(.61,.64,.69),water*(.56+.44*paved));
    let rough=mix(.17,.38,smoothstep(3.,48.,footprint));
    let sky=environment_light(vec3f(-view.x,abs(view.y),-view.z),rough);
    let fresnel=.02+.98*pow(1.-saturate(view.y),5.);
    let film=.32*water*(1.+water*water)/(1.+.008*footprint);
    return mix(damp,sky,fresnel*film*paved);
}

fn airfield(p:vec2f,view:vec3f,beam:f32,px:vec3f,py:vec3f,wet:f32)->vec4f{
    if(f.eye.y<0.){
        return vec4f(land_light(vec3f(.08),vec3f(0,1,0),beam,8.),wet);
    }
    let footprint=max(length(px),length(py));
    let x=abs(p.x);
    let end=f.scene.field.y-abs(p.y);
    let aa=clamp(footprint*.38,.025,2.);
    let wide=clamp(.6*(abs(px.xz)+abs(py.xz)),vec2f(.02),vec2f(2.));
    let weathering=mat2x2f(.8,.6,-.6,.8)*p;
    let patches=.6*noise(weathering*.029)+.4*noise(p*.091+weathering*.038);
    var base=vec3f(0.);
    var tilt=vec2f(0.);
    var rough=.95;
    let taxi=abs(p.x-122.);
    let apron=p.x>100. && apron_distance(p)<0.;
    let z=abs(p.y);
    let road=p.x>135. && service_lane(p)<3. && !apron;
    var route=vec2f(1e4);
    let bend=z>=2000. && p.x>=0.;
    let ramp=z>660. && z<1100. && p.x>1.;
    if(bend || ramp || (p.x>28. && p.x<=runway_half_width)){
        route=turnout(p);
    }
    let taxiway=!road && (p.x>runway_half_width || (p.x>28. && (z<16. || any(abs(route)<vec2f(14.)))));
    let runway=x<36. && end>=0.;
    var lights=vec3f(0);
    var film=wet;
    {
        var grit=vec3f(0.);
        if(footprint<.1){
            let samples=surface_patches(p*.5);
            grit=samples.weights.x*micro_surface(12,samples.a,px.xz*.5,py.xz*.5)
                +samples.weights.y*micro_surface(12,samples.b,px.xz*.5,py.xz*.5)
                +samples.weights.z*micro_surface(12,samples.c,px.xz*.5,py.xz*.5);
        }
        let grain=saturate(.56+.58*grit.z);
        let paving=noise(p*vec2f(.13,.004));
        let streaks=noise(p*vec2f(.76,.025));
        let binder=mix(vec3f(.049,.053,.059),vec3f(.102,.102,.097),.58*paving+.42*patches);
        base=binder*(.69+.38*grain+.22*streaks);
        tilt=.74*grit.xy;
        rough=.76+.16*grit.z+.07*paving;
        if(apron){
            let stain=.55*patches+.3*noise(weathering*.17)+.15*noise(p*.51);
            base=vec3f(.142,.138,.128)*(.51+.46*grain+.42*stain);
        }
        if(road){
            let tracks=abs(service_lane(p)+2.3);
            base=vec3f(.114,.102,.086)*(.55+.55*grain+.3*patches+.15*smoothstep(.04,.55,tracks));
        }
        if(footprint<.35){
            let aggregate=micro_surface(14,p.yx*.13,px.zx*.13,py.zx*.13);
            let stone=grain_scan(p/17.+.15*patches,0,px.xz/17.,py.xz/17.);
            let fade=1.-smoothstep(.06,.35,footprint);
            let flecks=clamp(stone.z-.93,-.55,.55);
            base*=1.+fade*(.31*flecks+.35*aggregate.z);
            tilt+=fade*(.18*stone.xy+.27*aggregate.yx);
            rough+=fade*.11*aggregate.z;
        }
        var white=0.;
        var gold=0.;
        var deposit=0.;
        if(runway){
            if(end>72. && end<1340.){
                let lane=abs(p.x-1.6*(noise(vec2f(p.y*.009,4.3))-.5));
                let axle=lane-3.1;
                let rubber=exp(-.055*axle*axle)+.24*exp(-.32*abs(lane-8.));
                let scuffs=.24+.49*streaks+.27*noise(p*vec2f(3.,.043));
                deposit=rubber*scuffs*smoothstep(72.,300.,end)*(1.-smoothstep(410.,1340.,end));
            }
            if(abs(p.y+1320.)<87.){
                let repair=p.x+15.+3.*noise(vec2f(p.y*.005,9.));
                let edge=max(abs(repair)-6.2,abs(p.y+1320.)-84.)+.39*(patches-.5);
                let resurfaced=1.-smoothstep(-aa,aa,edge);
                base*=1.-.29*resurfaced;
                rough-=.09*resurfaced;
            }
            if(footprint<.65 && patches>.55){
                let fault=abs(noise(p*vec2f(.48,.087)+.18*weathering)-.48);
                let seal=(1.-smoothstep(.003,.012+.2*footprint,fault))*smoothstep(.55,.79,patches);
                base*=1.-.47*seal*(1.-smoothstep(.04,.65,footprint));
            }
            base*=1.-.81*deposit;
            rough-=.19*deposit;
            white=stripe(x-32.,.36,wide.x);
            if(end>119.){
                let dash=abs(fract((p.y+15.)/60.)-.5)*60.;
                white=max(white,stripe(x,.46,wide.x)*stripe(dash,15.,wide.y));
                white=max(white,stripe(x-13.,3.4,wide.x)*stripe(end-320.,23.,wide.y));
                let bars=stripe(abs(x-13.)-1.55,.78,wide.x);
                white=max(white,bars*stripe(min(abs(end-160.),min(abs(end-475.),abs(end-625.))),12.,wide.y));
            }else{
                white=max(white,stripe(end-3.,1.,aa));
                let keys=stripe(fract(x/4.)-.5,.255,wide.x/4.);
                if(x>3. && x<31.){white=max(white,keys*stripe(end-28.,15.,wide.y));}
                white=max(white,runway_number(vec2f(p.x,end-80.),p.y<0.,aa));
            }
        }else if(taxiway){
            if(z<2000.){gold=stripe(taxi,.2,wide.x);}
            if(apron && p.x>121. && p.x<180. && abs(z-1750.)<150.){
                let stand=abs(fract((z-1750.+.33*(p.x-122.))/63.+.5)-.5)*63.;
                if(z<1770. || z>1820. || p.x<148.){gold=max(gold,stripe(stand,.16,aa));}
                let bay=abs(vec2f(p.x-173.,z-1797.));
                if(bay.x<6. && bay.y<4.8){
                    white=max(white,stripe(min(abs(bay.x-5.),bay.x),.085,aa));
                    base*=.87+.22*grain-.22*smoothstep(.3,.91,streaks);
                }
            }
        }else if(!road){
            base=mix(base,vec3f(.15,.135,.113)*(.65+.6*grain),.46+.21*patches);
            if(end<0. && x<26.){gold=stripe((fract((end+.7*x)/24.)-.5)*24.,.8,aa);}
        }
        if(bend){
            gold=max(gold,stripe(route.y,.2,aa));
        }
        if(ramp){
            gold=max(gold,stripe(route.x,.2,aa));
        }
        if(z<30. && p.x>=0. && p.x<=122.){
            let corner=length(vec2f(max(0.,abs(p.x-61.)-31.),30.-z))-30.;
            gold=max(gold,stripe(corner,.2,aa));
        }
        if(p.x>60. && ((z<13.) || (z>2000. && abs(route.y)<13.))){
            gold=max(gold,stripe(abs(p.x-70.)-1.,.23,wide.x));
        }
        let wear=(.61+.25*grain+.21*patches)*(1.-.47*deposit);
        base=mix(base,vec3f(.76,.77,.70)*wear,white);
        base=mix(base,vec3f(.93,.53,.046)*wear,gold);
        let marking=max(white,gold);
        let drainage=.095*(streaks-.5)+.085*(paving-.5)+.11*(grain-.56);
        film=saturate(wet*(.97+drainage*(1.-smoothstep(.2,2.,footprint))-.11*deposit-.08*marking));
        tilt*=1.-.32*marking-.31*wet;
        base*=1.-.24*wet;
        rough=clamp((rough-.12*marking)*(1.-.61*wet),.18,1.);
    }
    if(end>0. && abs(x-33.5)<7.){
        let lamp=length(vec2f(x-33.5,(fract(p.y/48.+.5)-.5)*48.));
        lights=vec3f(1.15,1.07,.89)*runway_lamp(lamp,.20,aa);
    }
    if(abs(end-5.)<4. && x<34.){
        let lamp=length(vec2f((fract(x/3.5+.5)-.5)*3.5,end-5.));
        lights=select(vec3f(.08,1.6,.42),vec3f(2.,.06,.03),view.z*p.y<0.)*runway_lamp(lamp,.25,aa);
    }
    let normal=normalize(vec3f(tilt.x,1.,-tilt.y));
    let fill=local_light(vec3f(p.x+f.scene.field.x-f.region.x,8.,p.y-f.region.y),normal)
        +vec3f(.29,.40,.56)*sky_fill(normal,8.)+vec3f(.20,.18,.14)*f.light.w;
    var color=lights+base*fill;
    let nl=saturate(dot(normal,f.key.xyz));
    if(beam*nl>0.){color+=beam*sunlight_brdf(base,normal,view,rough,0.,nl,f.light.rgb);}
    return vec4f(color,film);
}
