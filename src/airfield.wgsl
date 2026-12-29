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

fn on_apron(p:vec2f)->bool{
    return p.x>110. && p.x<202. && abs(p.y-1790.)<250.;
}

fn taxi_pavement(p:vec2f,exit:f32)->bool{
    let connector=p.x>28. && p.x<122. && exit<14.;
    return (abs(p.x-122.)<14. && abs(p.y)<2054.) || on_apron(p) || connector;
}

fn paved_ground(p:vec2f)->bool{
    let exit=abs(fract((p.y+340.)/680.)-.5)*680.;
    return (abs(p.x)<43. && abs(p.y)<f.field.y+76.) || taxi_pavement(p,exit);
}

fn airfield(p:vec2f,view:vec3f,beam:f32,px:vec3f,py:vec3f)->vec4f{
    let footprint=max(length(px),length(py));
    let x=abs(p.x);
    let end=f.field.y-abs(p.y);
    let aa=clamp(footprint*.38,.025,2.);
    let wide=clamp(.6*(abs(px.xz)+abs(py.xz)),vec2f(.02),vec2f(2.));
    let patches=noise(p*.052);
    var base=vec3f(0.);
    var tilt=vec2f(0.);
    var rough=.95;
    let taxi=abs(p.x-122.);
    let exit=abs(fract((p.y+340.)/680.)-.5)*680.;
    let taxiway=taxi_pavement(p,exit);
    let runway=x<36. && end>=0.;
    var lights=vec3f(0);
    let paved=paved_ground(p);
    if(f.eye.y<0.){
        return vec4f(land_light(select(vec3f(.11,.12,.02),vec3f(.1),paved),vec3f(0,1,0),beam,10.),0.);
    }
    if(paved){
        let grit=micro_surface(12,p*.5,px.xz*.5,py.xz*.5);
        let grain=saturate(.56+.58*grit.z);
        let seam=abs(fract(p/6.+.5)-.5)*6.;
        let joints=stripe(min(seam.x,seam.y),.022,aa);
        let tile=hash(floor(p/6.));
        base=vec3f(.118,.117,.113)*(.55+.6*grain+.24*patches+.12*tile-.3*joints);
        tilt=.74*grit.xy;
        rough=.79+.16*grit.z+.08*joints;
        if(footprint<.35){
            let aggregate=micro_surface(14,p.yx*.13,px.zx*.13,py.zx*.13);
            let stone=terrain_scan(p/17.,0,px.xz/17.,py.xz/17.);
            let fade=1.-smoothstep(.06,.35,footprint);
            let flecks=clamp(dot(stone.base,vec3f(2.2))-.93,-.55,.55);
            base*=1.+fade*(.31*flecks+.35*aggregate.z);
            tilt+=fade*(.18*stone.normal.xy+.27*aggregate.yx);
            rough+=fade*.11*aggregate.z;
        }
        var white=0.;
        var gold=0.;
        if(runway){
            let rubber=exp(-.21*pow(abs(x-1.65),2.))+.37*exp(-.55*abs(x-5.));
            let scuffs=noise(p*vec2f(3.,.043));
            let deposit=rubber*scuffs*smoothstep(55.,360.,end)*(1.-smoothstep(410.,1340.,end));
            base*=1.-.62*deposit;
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
            if(exit<32. && p.x>2. && p.x<32.){
                gold=stripe(length(vec2f(p.x-32.,exit-30.))-30.,.19,aa);
            }
        }else if(taxiway){
            if(abs(p.y)<2040.){gold=stripe(taxi,.2,wide.x);}
            if(p.x<122.){gold=max(gold,stripe(exit,.2,aa));}
            if(exit<12.){gold=max(gold,stripe(abs(p.x-79.)-1.,.23,aa));}
            if(on_apron(p) && p.x>121. && p.x<187.){
                gold=max(gold,stripe((fract(p.y/60.)-.5)*60.,.16,aa));
            }
        }else{
            base*=.73;
            if(end<0. && x<26.){gold=stripe((fract((end+.7*x)/24.)-.5)*24.,.8,aa);}
        }
        let wear=.72+.28*grain;
        base=mix(base,vec3f(.76,.77,.70)*wear,white);
        base=mix(base,vec3f(.93,.53,.046)*wear,gold);
        let marking=max(white,gold);
        let wet=wetness(p+vec2f(f.field.x,0.)-f.region);
        tilt*=1.-.32*marking-.31*wet;
        base*=1.-.24*wet;
        rough=clamp((rough-.12*marking)*(1.-.61*wet),.18,1.);
    }else{
        let coarse=terrain_scan(p/41.,3,px.xz/41.,py.xz/41.);
        base=coarse.base;
        tilt=.4*coarse.normal.xy;
        let detail=1.-smoothstep(.28,2.7,footprint);
        if(detail>0.){
            let fine=terrain_scan(p/7.3,3,px.xz/7.3,py.xz/7.3);
            base=mix(base,fine.base,.45*detail);
            tilt+=.45*fine.normal.xy*detail;
            let shoots=micro_surface(18,p*.74,px.xz*.74,py.xz*.74);
            base*=1.+.54*shoots.z;
            tilt+=.63*shoots.xy;
        }
        if(f.epic>0.){
            let growth=detail_scan(p,18,px.xz,py.xz,3.8);
            let mottling=detail_scan(p,17,px.xz,py.xz,173.);
            base*=1.+.51*growth.z+.34*mottling.z;
            tilt+=.55*growth.xy;
        }
        let cut=fract((p.x+.15*p.y)/17.);
        base*=mix(vec3f(.50,.86,.40),vec3f(.78,1.,.52),patches)*(.92+.12*step(.5,cut));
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
    let color=lights+base*(headlight(vec3f(p.x+f.field.x-f.region.x,10.,p.y-f.region.y),normal)+vec3f(.29,.40,.56)*skylight(10.)+vec3f(.20,.18,.14)*f.light.w*select(0.,1.,paved))+beam*sunlight_brdf(base,normal,view,rough,0.,saturate(dot(normal,f.key.xyz)));
    return vec4f(color,select(0.,1.,paved));
}
