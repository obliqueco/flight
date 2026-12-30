struct SceneData {
    controls: vec4f, devices: vec2f, gear: f32, heat: f32,
    engine: vec4f,
    impact:vec4f, wreck:vec4f, fragments:array<mat4x4f,13>,
    struts:vec4f, wheels:vec4f, field:vec2f, shot_count:f32, damage:f32,
    pendant:vec4f,
    rockets:array<mat4x4f,4>, flares:array<vec4f,4>, motors:vec4f,
    fire_groups:vec4f, wind:vec2f,
    fighters:array<mat4x4f,7>, hostile:array<mat4x4f,3>,
    catapult:vec4f,
    ship_x:vec4f, ship_y:vec4f, ship_depth:vec4f,
    scar:vec4f, skid:array<vec4f,32>,
    trace_roots:vec4f, stations:array<vec4f,4>,
    water_motion:vec4f, wakes:array<mat2x4f,32>,
    splashes:array<vec4f,48>, splash_tiles:array<vec4f,64>,
}

fn light_space(p:vec3f)->vec3f {
    let x=normalize(cross(f.key.xyz,vec3f(0,1,0)));
    let y=cross(x,f.key.xyz);
    let q=(p-f.scene.wreck.xyz)*select(1.,.22,f.scene.impact.y>0.);
    return vec3f(dot(q,x)/11.,dot(q,y)/11.,.5-dot(q,f.key.xyz)/24.);
}

fn water_shadow(p:vec3f)->f32{
    return subject_shadow(p)*carrier_shadow(p);
}

fn jet_wash(point:vec3f,depth:f32,pixel:f32)->vec4f{
    if(f.water.w<=0. || f.scene.impact.y!=0.){return vec4f(0.);}
    let delta=point-f.model[3].xyz;
    let trail=dot(delta,f.model[2].xyz)-6.;
    let x=dot(delta,f.model[0].xyz);
    if(trail<0. || trail>65. || abs(x)>15.){return vec4f(0.);}
    let wash=f.water.w*smoothstep(.1,.9,depth)*smoothstep(0.,6.,trail)*(1.-smoothstep(19.,65.,trail));
    let noise_uv=point.xz-.023*f.scene.water_motion.xy;
    let eddy=foam_map(noise_uv,1271.,pixel)-.5;
    let radius=(abs(x)-1.04)/(.68+.135*trail);
    let ridge=1.04+2.28*(1.-exp(-.145*trail))+.053*trail;
    let outward=abs(x)-ridge+.72*eddy.b;
    let width=.65+.05*trail;
    let fan=exp(-outward*outward/(width*width));
    let air=wash*exp(-radius*radius);
    let cap=wash*fan*(.57+.52*eddy.r)+.16*air;
    let slope=eddy.rb*(.49*air+.37*cap)+sign(x)*f.model[0].xz*cap*(.15*sin(4.4*outward));
    let heat=air*(1.-smoothstep(6.,23.,trail))*(.56+.82*eddy.r);
    return vec4f(slope,cap,heat);
}

fn water_interaction(color:vec3f,water_point:vec3f,depth:f32,w:vec2f,light:f32)->vec3f{
    let wash=jet_wash(water_point,depth,.02);
    return color+vec3f(1.,.39,.105)*wash.w*(.06+.24*augmentation());
}

fn transient_light(color:vec3f,world:vec3f,n:vec3f)->vec3f{
    var col=color;
    if(f.scene.impact.y>0. && f.scene.impact.z==0.){
        col=impact_light(col,world-f.model[3].xyz,n);
    }
    for(var i=0u;i<u32(f.scene.shot_count);i++){
        let source=f.scene.flares[i];
        let t=source.w;
        let delta=source.xyz-world;
        let d2=dot(delta,delta);
        if(d2>10000.){continue;}
        if(t<0.){
            let light=saturate(-t-.01)*(.14+saturate(dot(n,normalize(delta))));
            col+=vec3f(1.,.32,.076)*light*2.2/(.5+d2);
        }else{
            let grain=noise(delta.xz*.27)+.46*noise(delta.xz*1.3);
            let char=(1.-smoothstep(32.,350.,d2*(.4+grain)))*smoothstep(.04,.42,t);
            let flicker=.89+.12*sin(21.*t)+.07*sin(35.*t+2.)+.21*(grain-.7);
            let flash=16.*exp(-10.*t)+2.6*exp(-2.8*t)+(1.-smoothstep(7.,11.,t))*flicker;
            let facing=saturate(dot(n,normalize(delta+vec3f(0,7,0))));
            col=col*(1.-char*.93)+vec3f(1.,.18,.021)*flash*(.12+facing)*85./(65.+d2);
        }
    }
    return col;
}

fn shade_ground(v:Ground,dist:f32)->vec3f{
    let view=normalize(f.eye.xyz-v.world);
    var n=normalize(v.normal);
    var col:vec3f;
    let h=v.world.y;
    let p=v.local;
    let footprint=max(.0001,length(fwidth(p)));
    let px=dpdx(p);
    let py=dpdy(p);
    let radius=distance(f.eye.xz,v.world.xz);
    if(radius>=7440. || h< -100. || (h<0. && radius<4800.)){discard;}
    let field=v.world.xz+f.region-vec2f(f.scene.field.x,0.);
    let edge=max(abs(field.x)-208.,abs(field.y)-f.scene.field.y-84.);
    let unresolved=smoothstep(2.,10.,footprint);
    var pavement=field;
    var verge=100.;
    var paved=0.;
    if(footprint<=3. && abs(field.x)<runway_half_width-4. && abs(field.y)<f.scene.field.y+40.){
        verge=-4.;
        paved=1.;
    }else if(edge<100.){
        let jitter=f.temporal.yz*vec2f(f.right.w,f.up.w)*vec2f(.5,-.5);
        pavement-=(px.xz*jitter.x+py.xz*jitter.y)*unresolved*min(1.,runway_half_width/footprint);
        verge=pavement_distance(pavement)+.36*(noise(pavement*.51)-.5)*(1.-unresolved);
        paved=pavement_coverage(pavement,verge,px.xz,py.xz,footprint);
    }
    let blend=smoothstep(1600.,3650.,dist/f.scenery_scale)*smoothstep(8.,96.,verge);
    if(blend>=1. || h<0.){return ridge_light(v.world,radius,max(length(px),length(py)));}
    var ground_light=direct_light(v.world);
    if(ground_light>0.){ground_light*=subject_shadow(v.world)*airfield_shadow(field);}
    var rain=surface_rain(v.world.xz);
    if(paved<1.){
        col=hillslope(v,n,view,dist,ground_light,px,py);
        if(verge<28.){
            let dry=noise(field*vec2f(.14,.045));
            let shoulder=1.-smoothstep(.2,2.+4.*dry,verge);
            let cut=1.-smoothstep(3.,14.+12.*dry,verge);
            col*=mix(vec3f(1.),vec3f(1.09,1.04,.87),cut);
            col=mix(col,land_light(vec3f(.163,.135,.094)*(.65+.68*dry),n,ground_light,h),shoulder*.68);
        }
    }
    if(paved>0.){
        let asphalt=airfield(pavement,view,ground_light,px,py,rain.x);
        col=mix(col,asphalt.rgb,paved);
        rain.x=mix(rain.x,asphalt.a,paved);
    }
    if(rain.x>0. && f.eye.y>=0. && dist<2500.){
        let fade=unresolved*smoothstep(0.,.1,paved);
        var wet=col;
        if(fade<1.){wet=wet_ground(col,v.world,n,view,footprint,paved,rain);}
        if(fade>0.){wet=mix(wet,wet_pavement(col,view,footprint,paved,rain.x),fade);}
        col=mix(wet,col,smoothstep(1500.,2500.,dist));
    }
    col*=yard_contact(field);
    if(f.scene.impact.y==0. && f.model[3].y-h<10.){
        col*=contact_shade(v.world,f.model,f.scene.gear);
    }
    if(f.scene.scar.z>0.){col=scar_surface(col,v.world,paved);}
    if(blend>0.){
        col=mix(col,ridge_light(v.world,radius,max(length(px),length(py))),blend);
    }

    return transient_light(col,v.world,n);
}
