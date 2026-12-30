fn engine_output(right:bool)->f32{
    let stage=(u32(f.scene.damage)>>select(18u,20u,right))&3u;
    return vec4f(1.,.78,.42,0.)[stage];
}
fn augmentation()->f32{
    return f.scene.engine.y*smoothstep(.5,.96,f.scene.engine.x)*smoothstep(0.,.16,f.scene.engine.w);
}
fn aperture()->f32{
    let dry=smoothstep(.54,.995,f.scene.engine.x);
    return mix(1.-.22*dry,1.06,augmentation());
}
// Blackbody-like emission: red appears first, then green and blue catch up.
fn incandescence(temperature:f32)->vec3f{
    return vec3f(12.,9.,6.5)*exp(vec3f(4.56,8.1,12.3)*(1.-1./max(.05,temperature)));
}
fn hot_section(p:vec3f,footprint:f32,burn:f32,turbine:bool)->vec3f{
    let q=vec2f(abs(p.x)-1.04,p.y);
    if(turbine){
        let r=length(q);
        let vane=cos(21.*atan2(q.x,q.y))*smoothstep(3.,9.,r/footprint);
        let ring=exp(-1700.*pow(abs(r-.45),2.))+.55*exp(-1300.*pow(abs(r-.262),2.));
        let liner=.12+.06*vane+.035*cos(76.*r);
        let hot=incandescence(f.scene.heat);
        let amber=vec3f(hot.r,.34*hot.r+.4*hot.g,.045*hot.r+.6*hot.b);
        let metal=amber*(liner+ring*(1.15+.5*vane));
        let flame=vec3f(1.,.44,.105)*burn*2.2*(liner+1.16*ring);
        return vec3f(.012,.015,.021)+(metal+flame)*(1.-smoothstep(.42,.59,r));
    }
    let rib=.5+.5*cos(48.*atan2(q.x,q.y))*(1.-smoothstep(.035,.105,footprint));
    let ring=.68+.2*rib+.12*cos(59.*p.z);
    let exit=smoothstep(6.1,7.,p.z);
    return ring*(vec3f(.034,.039,.053)*exit+incandescence(f.scene.heat*mix(.84,.52,exit))
        +vec3f(1.,.31,.06)*burn*(.64-.57*exit));
}
struct Articulated { local:vec3f, normal:vec3f, tangent:vec3f }
// Hostile jets fold the same gear, without simulated wheel spin or struts.
fn undercarriage(p:vec3f,n:vec3f,t:vec3f,id:u32,gear:f32,simulated:f32)->Articulated{
    let nose=id==22u || id==24u;
    let leg=select(select(1u,2u,p.x>0.),0u,nose);
    let hinge=select(vec3f(sign(p.x)*1.062,-.237,1.39),vec3f(0,-.125,-4.81),nose);
    let axle=select(vec3f(0,-2.172,1.53),vec3f(0,-2.284,-4.97),nose);
    let lateral=vec3f(1,0,0);
    let vertical=vec3f(0,1,0);
    var v=Articulated(p,n,t);
    let spin=id>=24u;
    if(spin){
        let a=f.scene.wheels[leg]*simulated;
        v=Articulated(axle+rotate(p-axle,lateral,a),rotate(n,lateral,a),rotate(t,lateral,a));
    }
    let along=hinge.y-p.y;
    let travel=select(clamp((along-1.26)/.375,0.,1.),1.,spin);
    let stroke=f.scene.struts[leg]*simulated;
    v.local.y+=stroke*travel;
    if(!spin){
        let knee=1.-smoothstep(.04,.18,abs(along-1.421));
        v.local.z+=select(1.,-1.,nose)*knee*stroke*.45;
    }
    if(nose){
        let steer=-f.scene.struts.w*travel*simulated;
        v=Articulated(hinge+rotate(v.local-hinge,vertical,steer),
            rotate(v.normal,vertical,steer),rotate(v.tangent,vertical,steer));
    }
    let fold=select(1.,-1.,nose)*radians(90.)*(1.-smoothstep(1./6.,1.,gear));
    return Articulated(hinge+rotate(v.local-hinge,lateral,fold),
        rotate(v.normal,lateral,fold),rotate(v.tangent,lateral,fold));
}
fn gear_door(p:vec3f,n:vec3f,t:vec3f,id:u32,gear:f32)->Articulated{
    let side=sign(p.x);
    let axis=vec3f(0,0,1);
    var hinge=vec3f(side*.826,-.933,0);
    var angle=radians(-93.);
    if(id==19u){
        hinge=vec3f(side*.389,-.685,0);
        angle=radians(101.);
    }else if(id==20u){
        hinge=vec3f(side*1.603,-.912,0);
        angle=radians(97.);
    }
    angle*=side*smoothstep(0.,1./6.,gear);
    return Articulated(hinge+rotate(p-hinge,axis,angle),rotate(n,axis,angle),rotate(t,axis,angle));
}
fn aircraft(p:vec3f,n:vec3f,t:vec3f,id:u32,finish:u32)->Articulated{
        if(finish==16u){return Articulated(folded_skin(p),vec3f(0,sign(p.y),0),vec3f(1,0,0));}
        if(finish>=14u){return tailhook(p,n,finish);}
        let faults=u32(f.scene.damage)>>4u;
        if((id==19u || id==22u || id==24u) && (faults&8u)!=0u){
            if(id==19u){return gear_door(p,n,t,id,0.);}
            return Articulated(vec3f(0.),n,t);
        }
        if(id>=22u){return undercarriage(p,n,t,id,f.scene.gear,1.);}
        if(id>=19u){return gear_door(p,n,t,id,f.scene.gear);}
        if(id==18u){
            let center=vec2f(sign(p.x)*1.04,0.);
            let radial=p.xy-center;
            let u=saturate((p.z-6.17)/.8);
            let open=aperture()-1.;
            let scale=1.+open*smoothstep(0.,1.,u);
            let slope=radial*open*7.5*u*(1.-u);
            let normal=vec3f(n.xy,scale*n.z-dot(n.xy,slope));
            return Articulated(vec3f(center+radial*scale,p.z),normal,vec3f(t.xy*scale+slope*t.z,t.z));
        }
        // Local axes are right, up, aft. Rotate each rigid mesh and its
        // normals about the hinge using the actuator's actual deflection.
        let side=sign(p.x);
        var hinge=vec3f(0,.08,3.);
        var axis=vec3f(1,0,0);
        var angle=0.;
        switch id {
            case 11u: { angle=f.scene.controls.x; }
            case 12u: {
                let jammed=(faults & select(1u,2u,side>0.))!=0u;
                angle=select(-side*f.scene.controls.y,0.,jammed);
                if(wing_stage(side>0.)>=3u){angle=.24;}
            }
            case 13u: { hinge=vec3f(0,-.04,5.8); angle=f.scene.controls.z; }
            case 14u: {
                hinge=vec3f(side*1.39,0,5.48);
                axis=normalize(vec3f(side*.38,1,0));
                angle=-f.scene.controls.w;
            }
            case 15u: { hinge=vec3f(0,.202,3.793); angle=-f.scene.devices.x; }
            case 16u: { hinge=vec3f(0,-.121,3.793); angle=f.scene.devices.x; }
            case 17u: {
                hinge=vec3f(side*2.2,.128,-1.51);
                axis=normalize(vec3f(3.8,-side*.0456,side*3.65));
                angle=-f.scene.devices.y;
            }
            default: {}
        }
        let local=hinge+rotate(p-hinge,axis,angle);
        return Articulated(local,rotate(n,axis,angle),rotate(t,axis,angle));
}
// Alpha marks hostile ships. Opaque geometry never blends with it.
const hostile_hull=.75;
fn wing_stage(right:bool)->u32 {
    return (u32(f.scene.damage)>>select(0u,8u,right))&7u;
}
fn component(id:u32)->mat4x4f {
    if((id==1u || id==2u) && wing_stage(id==2u)==4u){
        if(f.scene.impact.y>0.){return mat4x4f();}
        return f.scene.fragments[id];
    }
    if(f.scene.impact.y>0.){return f.scene.fragments[id];}
    return mat4x4f(vec4f(1,0,0,0),vec4f(0,1,0,0),vec4f(0,0,1,0),vec4f(0,0,0,1));
}
@vertex fn cast_shadow(@location(0) p:vec3f,@location(5) params:vec4u,@builtin(instance_index) id:u32)->@builtin(position) vec4f{
    let v=aircraft(p,vec3f(0),vec3f(0),id,params.x);
    let offset=component(params.w)*vec4f(v.local,1);
    return vec4f(light_space((f.model*vec4f(offset.xyz,0)).xyz),1.);
}
@vertex fn geometry(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) c:vec4f,
                    @location(3) uv:vec2f,@location(4) t:vec4f,@location(5) params:vec4u,
                    @builtin(instance_index) instance:u32)->Varyings{
    let id=instance&31u;
    if(id==0u){
        var local=p;
        var normal=n;
        if(params.x==1u){
            let pole=sign(p.z)*1600.;
            let along=p.z-pole;
            let wind=normalize(f.front.zw+vec2f(.001,0.));
            let turn=mat2x2f(vec2f(wind.y,-wind.x),wind);
            let wave=.045*along*sin(6.*f.eye.w-2.4*along);
            let offset=turn*vec2f(p.x+wave,along);
            local=vec3f(-78.+offset.x,p.y-.068*along*along*(1.-smoothstep(2.,14.,f.storm.y)),pole+offset.y);
            let axis=turn*n.xz;
            normal=vec3f(axis.x,n.y,axis.y);
        }
        var point=local+vec3f(f.scene.field.x-f.region.x,8.,-f.region.y);
        if(params.x>=3u){
            let pixel=2.*length(f.up.xyz)*distance(point,f.eye.xyz)/f.up.w;
            let r=select(.14,.26,params.x==6u)+pixel*mix(1.1,1.52,f.light.w);
            let corner_uv=(uv*2.-1.)*r;
            point+=normalize(f.right.xyz)*corner_uv.x+normalize(f.up.xyz)*corner_uv.y-f.look.xyz*min(1.,.018+pixel*.52);
        }
        return Varyings(f.vp*vec4f(point,1),point,normal,c,local,uv,t,vec3f(32.,f32(params.x),0.));
    }
    if(id>=28u){
        var model=f.scene.rockets[id-28u];
        if(instance>=60u){model=f.scene.hostile[id-28u];}
        let world=model*vec4f(p,1);
        let basis=mat3x3f(model[0].xyz,model[1].xyz,model[2].xyz);
        return Varyings(f.vp*world,world.xyz,basis*n,c,p,uv,vec4f(basis*t.xyz,t.w),vec3f(-1.,vec2f(params.yz)/255.));
    }
    if(id>=26u){
        let index=instance>>5u;
        let origin=carrier_origin(index);
        let flag=vec4f(c.rgb,select(1.,hostile_hull,index>=2u));
        if(params.x==13u){
            return rope_vertex(p,n,uv,params.w,origin);
        }
        var point=origin+deck_motion(p,params.w,origin,index);
        if(id==27u && params.w==6u){
            let across=normalize(vec2f(1.,.151));
            let side=sign(dot(p.xz,across));
            let extension=p.y-19.3;
            point+=vec3f(across.x*side*.8,-1.,across.y*side*.8)*extension;
        }
        return Varyings(f.vp*vec4f(point,1),point,n,flag,p,uv,t,vec3f(f32(params.x),1.,1.));
    }
    if(instance>=32u){
        var model=f.scene.fighters[(instance>>5u)-1u];
        let gear=model[0].w;
        model[0].w=0.;
        model[1].w=0.;
        var v=Articulated(p,n,t.xyz);
        if(id>=22u){v=undercarriage(p,n,t.xyz,id,gear,0.);}
        else if(id>=19u){v=gear_door(p,n,t.xyz,id,gear);}
        let point=model*vec4f(v.local,1);
        let basis=mat3x3f(model[0].xyz,model[1].xyz,model[2].xyz);
        let stripe=p.y>2.1 || (abs(p.x)>4.9 && abs(p.x)<5.8);
        let paint=select(c.rgb*vec3f(.72,.77,.82),vec3f(.74,.076,.028),stripe);
        return Varyings(f.vp*point,point.xyz,basis*v.normal,vec4f(paint,c.a),v.local,uv,
                        vec4f(basis*v.tangent,t.w),vec3f(-2.-select(f32(params.x),0.,params.x>=14u),vec2f(params.yz)/255.));
    }
    let v=aircraft(p,n,t.xyz,id,params.x);
    let model=f.model*component(params.w);
    let point=model*vec4f(v.local,1);
    let basis=mat3x3f(model[0].xyz,model[1].xyz,model[2].xyz);
    return Varyings(f.vp*point,point.xyz,basis*v.normal,c,select(v.local,p,params.x==2u),uv,
                    vec4f(basis*v.tangent,t.w),vec3f(select(f32(params.x),0.,params.x==14u || params.x==15u),vec2f(params.yz)/255.));
}

fn shade(v:Varyings,dist:f32)->vec3f{
    let view=normalize(f.eye.xyz-v.world);
    var n=normalize(v.normal);
    var col:vec3f;
    let h=v.world.y;
    let p=v.local;
    let footprint=max(.0001,length(fwidth(p)));
    let variation=dot(dpdx(n),dpdx(n))+dot(dpdy(n),dpdy(n));
    let px=dpdx(p);
    let py=dpdy(p);
    let dx=dpdx(v.uv);
    let dy=dpdy(v.uv);
    if(v.params.x==32.){
        if(v.params.y>=3.){return field_lamp(v,view,dist);}
        if(v.params.y==2.){fence_wire(p,px,py,dist);}
        if(dot(n,view)<0.){n=-n;}
        let panel=dot(p,vec3f(1.,.05,1.));
        let ribs=.045*cos(panel*14.)*(1.-smoothstep(.05,.37,footprint));
        let paint=pow(v.color.rgb,vec3f(2.2))*(.86+.18*noise(p.xz*.32)+ribs);
        let bay=stand_point(p.xz);
        let inside=bay.x>179. && bay.x<218. && abs(bay.y)<28.45 && p.y<11.75;
        let sun=select(direct_light(v.world)*subject_shadow(v.world+.04*n),0.,inside);
        let fill=vec3f(.33,.42,.55)*skylight(h)*(.65+.35*n.y);
        var lit=paint*(fill+local_light(v.world,n))+sun*sunlight_brdf(paint,n,view,.58,.08,saturate(dot(n,f.key.xyz)),sun_at(h));
        var contact=.62+.38*smoothstep(0.,.85,p.y);
        if(abs(bay.y)<29.2 && bay.x>179. && bay.x<218.2 && abs(n.y)<.5){
            contact*=1.-.42*smoothstep(10.,12.,p.y);
            if(bay.x<180.1 && abs(bay.y)<25.5 && p.y<10.){
                contact*=1.-.56*smoothstep(8.,10.,p.y);
            }
        }
        if(inside){contact*=.21+.48*exp(-.14*(bay.x-179.));}
        if(v.color.r<.1 && v.color.b>.18){
            let tint=vec3f(.54,.84,1.)*(.084+.13*pow(1.-saturate(dot(n,view)),4.));
            lit+=tint*environment_light(reflect(-view,n),.21);
            lit+=vec3f(.4,.25,.13)*f.light.w*select(.08,.8,p.y>2.5);
        }
        lit+=paint*f.light.w*vec3f(.09,.076,.052);
        return mix(lit*contact,mist_light(),tile_fade(v.world.xz));
    }
    let bandit=v.params.x<=-2.;
    let finish=select(v.params.x,-v.params.x-2.,bandit);
    let is_ship=finish>=10. && finish<=13.;
    let damaged=damaged_part(v.params.x);
    var tear=vec2f(1.);
    if(!bandit && finish==0. && abs(v.color.a-.502)<.001 && f.scene.impact.y==0. && wing_stage(p.x>0.)>=3u){
        let holes=f.scene.fragments[0][0];
        let cut=select(holes.x,holes.z,p.x>0.);
        if(abs(abs(p.x)-cut)<.12){discard;}
    }
    // Only the painted skin tears. Leave the separate metalwork visible.
    if(damaged && finish==2.){tear=torn_edge(p);}
    if((is_ship || f.scene.impact.y>0.) && h<0. && (f.eye.y<0. || dist>1400.)){discard;}
    if(dot(n,view)<0.){n=-n;}
    let output=select(engine_output(p.x>0.),1.,bandit);
    let burn=select(augmentation()*output,.28,bandit);
    if(finish==3. || finish==4.){
        col=mix(vec3f(.012,.015,.021),hot_section(p,footprint,burn,finish==3.),output);
    }else if(finish==5.){
        let nav=select(vec3f(1.,.008,.002),vec3f(.003,1.,.036),p.x>0.);
        let flash=1.-smoothstep(.018,.056,abs(fract(f.eye.w*.94)-.5));
        col=nav*22.+vec3f(40.)*flash;
    }else if(finish==6.){
        col=vec3f(.004,.007,.01);
    }else if(finish==7.){
        let pulse=1.-smoothstep(.016,.095,abs(fract(f.eye.w*1.2)-.9));
        col=v.color.rgb*(2.+20.*pulse);
    }else{
        var beam=direct_light(v.world);
        if(beam>0.){beam*=subject_shadow(v.world+.024*n)*carrier_shadow(v.world+.08*n);}
        var arm=vec3f(1.,v.params.yz);
        var paint=v.color.rgb;
        if(finish==16.){
            let flat=normalize((f.model*vec4f(cross(py,px),0.)).xyz);
            n=faceForward(flat,-view,flat);
            let nick=noise(p.xz*91.);
            let rim=smoothstep(.9,1.,v.uv.y+.11*nick);
            let fold=smoothstep(.22,.72,v.uv.y);
            paint=mix(vec3f(.027,.032,.04),paint*(.48+.51*nick),fold);
            paint=mix(paint,vec3f(.83,.86,.91),rim);
            arm=vec3f(.51+.48*fold,.69-.28*fold-.18*rim,.34+.52*fold);
        }else if(finish==13.){
            let phase=6.283185*(6.*v.uv.y-21.*p.x);
            let detail=1.-smoothstep(.006,.029,abs(px.x)+abs(py.x)+.28*(abs(dx.y)+abs(dy.y)));
            let groove=detail*cos(phase);
            paint=vec3f(.255,.268,.28)*(1.+.32*groove);
            arm=vec3f(.95,.39-.08*groove,.81);
            n=normalize(n+.24*detail*sin(phase)*cross(v.tangent.xyz,n));
        }else if(finish==2. || is_ship){
            var surface_maps:Material;
            switch i32(finish){
                case 10: {surface_maps=deck_surface(v.uv,dx,dy);}
                case 11: {surface_maps=paint_maps(hull_maps,v.uv,dx,dy);}
                case 12: {surface_maps=paint_maps(fitting_maps,v.uv,dx,dy);}
                default: {surface_maps=paint_maps(detail_maps,v.uv,dx,dy);}
            }
            if(is_ship && finish!=10. && f.detail_layers>=5.){
                let hull=finish==11.;
                let scale=select(vec2f(.25),vec2f(.5,.125),hull);
                let offset=select(vec2f(.5,.75),vec2f(0.,.75),hull);
                let shift=select(vec2f(.25,0.),vec2f(0.,.125),hull);
                surface_maps=ship_finish(surface_maps,v.uv,dx,dy,scale,offset,shift,false);
            }
            paint*=surface_maps.base;
            if(is_ship && v.color.a<.9){paint=hostile_livery(paint,p,finish);}
            let t=normalize(v.tangent.xyz-n*dot(v.tangent.xyz,n));
            n=normalize(mat3x3f(t,cross(n,t)*v.tangent.w,n)*surface_maps.normal);
            arm*=surface_maps.arm;
            let deck_top=finish==10. && n.y>.65;
            if(deck_top && max(dot(px.xz,px.xz),dot(py.xz,py.xz))<.01){
                let grit=micro_surface(14,p.xz*.5,px.xz*.5,py.xz*.5);
                let roller=micro_surface(15,p.xz*.72,px.xz*.72,py.xz*.72);
                let coating=1.-smoothstep(.25,.7,arm.b);
                let slope=(.69*grit.xy+.88*roller.xy)*coating;
                n=normalize(n+vec3f(slope.x,0.,slope.y));
                paint*=1.+.44*grit.z*coating;
                arm.g=clamp(arm.g+.15*grit.z*coating,.18,1.);
            }else if(!deck_top){
                let repeats=select(8.,32.,finish==11.);
                let coat=micro_surface(13,v.uv*repeats,dx*repeats,dy*repeats);
                let pores=micro_surface(13,v.uv.yx*64.,dx.yx*64.,dy.yx*64.);
                let tooth=coat.xy+.44*pores.yx;
                n=normalize(n+t*tooth.x+cross(n,t)*v.tangent.w*tooth.y);
                paint*=1.-.095*coat.z;
                arm.g=clamp(arm.g+.21*coat.z+.105*pores.z,.12,1.);
            }
        }
        if(tear.x<.28){
            let wear=ragged_paint(p,tear,footprint,paint,arm);
            paint=wear.base;
            arm=wear.arm;
        }
        if(damaged && near_exhaust(p,output)){
            let burn_mark=burnt_coating(p,1.-output,footprint,paint,arm);
            paint=burn_mark.base;
            arm=burn_mark.arm;
        }
        var spill=FuelFilm();
        if(damaged && finish==2. && footprint<.14){
            spill=fuel_film(p,footprint);
            if(spill.wet>0.){
                let slick=vec3f(.25,.31,.295)+.14*spill.rim;
                paint*=mix(vec3f(1.),slick,spill.wet);
                arm.g=mix(arm.g,.105,spill.wet);
                let slope=(f.model*vec4f(spill.slope.x,0.,spill.slope.y,0.)).xyz;
                n=normalize(n+spill.wet*slope);
            }
        }
        var rain=vec2f(f.rainfall.w,0.);
        if(is_ship || bandit){rain=surface_rain(v.world.xz);}
        let water=rain.x;
        let player_skin=!is_ship && !bandit && (finish==1. || finish==2.) && f.scene.impact.y==0.;
        var soaked=select(0.,water*smoothstep(-.55,.3,n.y),finish<=2. || is_ship);
        if(player_skin){soaked=water*(.24+.76*smoothstep(-.55,.3,n.y));}
        var pool=.6;
        var runoff=0.;
        var rim=0.;
        if(soaked>0.){
            let smooth_normal=faceForward(normalize(v.normal),-view,normalize(v.normal));
            var tilt=vec3f(0.);
            if(finish==10.){
                let at=v.world.xz+f.region;
                pool=smoothstep(.95-.55*water,1.12-.55*water,.72*noise(at*.12)+.42*noise(at*.57));
                let rippled=ripples(v.world.xz,footprint,rain.y);
                tilt=vec3f(rippled.x,0.,rippled.y);
            }else if(player_skin){
                let pixel=min(length(px),length(py));
                let basis=mat3x3f(f.model[0].xyz,f.model[1].xyz,f.model[2].xyz);
                let local_n=transpose(basis)*smooth_normal;
                let drops=airframe_water(p,local_n,pixel);
                let gradient=basis*drops.xyz;
                tilt=gradient-smooth_normal*dot(gradient,smooth_normal);
                runoff=drops.w;
                rim=saturate(.25*length(tilt)+dot(tilt,vec3f(0.,.72,0.)+.55*f.key.xyz)-.3*dot(tilt,view));
                let shear=smoothstep(15.,135.,water_tracks[0].w);
                let sheet=vec2f(p.x+.4*p.y,p.z);
                let run=mix(noise(sheet*9.),noise(sheet*vec2f(42.,1.6)),shear);
                pool=saturate(.16+.58*run+.65*runoff);
            }
            paint*=1.-soaked*(.29*(1.-arm.b)+.34*runoff);
            n=normalize(mix(n,smooth_normal,soaked*(.3+.65*pool))+soaked*tilt);
            arm.g=mix(arm.g,mix(.36,.08,pool),soaked);
        }
        let r=reflect(-view,n);
        let roughness=clamp(sqrt(arm.g*arm.g+min(.16,.62*variation)),.105,1.);
        let edge=pow(1.-saturate(dot(n,view)),5.);
        let f0=mix(vec3f(.04),paint,arm.b);
        let fresnel=mix(f0,max(f0,vec3f(1.-roughness)),edge);
        var environment=environment_light(r,roughness);
        if(finish==10. && soaked>0.){environment=mix(environment,material_mirror(v.world,r,roughness,environment),soaked);}
        if(player_skin && f.trace>0. && dist<125. && (finish==1. || roughness<.55)){
            let outer=faceForward(normalize(v.normal),-view,normalize(v.normal));
            let polish=select(1.-smoothstep(.18,.55,roughness),1.,finish==1.);
            let signal=polish*max(fresnel.r,max(fresnel.g,fresnel.b));
            let weight=polish*smoothstep(.008,.023,signal)*(1.-smoothstep(80.,125.,dist));
            if(weight>0. && dot(r,outer)>.035){
                let local=airframe_radiance(v.world+outer*.017,r,roughness,environment);
                environment=mix(environment,local,weight);
            }
        }
        let sunlight=sun_at(h);
        if(finish==1.){
            let spec=saturate(dot(n,normalize(f.key.xyz+view)));
            let polish=1./(1.+min(8.,55.*variation));
            let glass=.142+.78*pow(1.-saturate(dot(n,view)),3.);
            col=mix(vec3f(.008,.022,.035),environment*vec3f(.74,.94,1.),glass);
            if(!bandit){col+=cabin_light(p)*(.35+.65*saturate(1.-dot(n,view)));}
            col+=warm*sunlight*beam*(6.*polish*pow(spec,900.*polish)+.21*pow(spec,26.));
        }else{
            let nl=saturate(dot(n,f.key.xyz));
            let sky=vec3f(.31,.443,.62)*sky_fill(n,h)*mix(vec3f(1.),f.sky_rise.rgb,smoothstep(0.,600.,h));
            let ground=vec3f(.072,.125,.16)*skylight(h);
            let fill=mix(ground,sky,.5+.5*n.y);
            col=arm.r*(paint*(1.-arm.b)*fill+fresnel*environment);
            if(beam*nl>0.){col+=beam*sunlight_brdf(paint,n,view,roughness,arm.b,nl,sunlight);}
            if(finish==10.){
                col*=deck_occlusion(v.world);
                col+=deck_lights(v.world,n,paint,footprint);
                // Standing water adds a clear coat over the rough deck.
                col=mix(col,environment,soaked*(.25+.6*pool)*(.02+.98*edge));
            }
            if(is_ship || bandit){col+=paint*local_light(v.world,n);}
            else{col+=paint*cabin_light(p);}
            if(is_ship){
                // Floodlights on the island keep the ship visible at night.
                col+=paint*vec3f(1.,.78,.52)*(.035+.13*saturate(n.y))*f.light.w;
            }
        }
        if(runoff>0.){
            let coat=.02+.98*edge;
            let reflection=mix(environment,skylight(h)*vec3f(.58,.69,.84),.7);
            let highlight=coat+(1.-coat)*(.104+.66*rim);
            col=mix(col*(1.-.32*runoff*soaked),reflection,soaked*runoff*highlight);
        }
        if(spill.wet>0.){
            let sky=skylight(h)*vec3f(.53,.68,.81);
            let shine=mix(environment,sky,.62);
            col=mix(col,shine,spill.wet*(.025+.41*spill.rim+.37*edge));
            col*=1.-.91*spill.puncture;
        }
    }
    if(!is_ship && !bandit && p.z>4.5 && finish!=3. && finish!=4.){
        let source=vec3f(sign(p.x)*1.04,0.,7.82);
        let delta=source-p;
        let facing=dot(n,normalize((f.model*vec4f(delta,0)).xyz));
        col+=vec3f(1.,.26,.068)*burn*(.29+saturate(facing))*1.3/(.35+dot(delta,delta));
    }
    if(finish==8.){
        let stator=incandescence(f.scene.heat)*output;
        col+=.27*vec3f(stator.r,.27*stator.r+.5*stator.g,stator.b);
    }
    if(finish==9.){col+=output*incandescence(f.scene.heat*mix(.42,.32,smoothstep(6.3,6.97,p.z)));}
    if(!is_ship && !bandit && finish>=0. && f.scene.impact.y>0.){
        if(finish==5. || finish==7.){col=vec3f(.01);}
        let grime=noise(p.xz*1.32)+.44*noise(p.xy*7.);
        let char=smoothstep(.04,1.4,f.scene.impact.x)*smoothstep(.21,1.19,grime+.21*p.z/6.+f.scene.scar.w*.48);
        col*=1.-char*(.25*f.scene.impact.w+.73*f.scene.scar.w);
    }
    if(f.scene.scar.z>0. && finish==10. && n.y>.6){
        col=scar_surface(col,v.world,1.);
    }

    return transient_light(col,v.world,n);
}
fn mirror_material(v:Varyings,dx:vec2f,dy:vec2f)->vec3f{
    let finish=select(v.params.x,-v.params.x-2.,v.params.x<=-2.);
    let view=normalize(f.eye.xyz-v.world);
    let normal=normalize(faceForward(v.normal,-view,v.normal));
    var base=v.color.rgb;
    switch i32(finish){
        case 1: {return .21*sky_fill(normal,v.world.y);}
        case 2: {base*=linear_paint(textureSampleGrad(detail_maps,linear_repeat,v.uv,0,dx,dy).rgb);}
        case 3,4: {return hot_section(v.local,.08,augmentation(),finish==3.)*engine_output(v.local.x>0.);}
        case 6: {return vec3f(.005,.007,.01);}
        case 10: {base*=textureSampleGrad(deck_paint,linear_repeat,v.uv,dx,dy).rgb;}
        case 11: {base*=linear_paint(textureSampleGrad(hull_maps,linear_repeat,v.uv,0,dx,dy).rgb);}
        case 12: {base*=linear_paint(textureSampleGrad(fitting_maps,linear_repeat,v.uv,0,dx,dy).rgb);}
        case 32: {base=pow(base,vec3f(2.2));}
        default: {}
    }
    if(damaged_part(v.params.x)){
        let p=v.local;
        let pixel=distance(f.eye.xyz,v.world)/f.up.w;
        if(finish==2.){
            let edge=torn_edge(p);
            if(edge.x<.28){base=ragged_paint(p,edge,pixel,base,vec3f(1.)).base;}
            if(pixel<.14){base*=1.-.7*fuel_film(p,pixel).wet;}
        }
        let output=engine_output(p.x>0.);
        if(near_exhaust(p,output)){base=burnt_coating(p,1.-output,pixel,base,vec3f(1.)).base;}
    }
    var light=direct_light(v.world);
    if(finish>=10. && finish<=12.){
        if(v.color.a<.9){base=hostile_livery(base,v.local,finish);}
        light*=carrier_shadow(v.world+.08*normal);
    }
    let lit=land_light(base,normal,light,v.world.y);
    return lit+base*(vec3f(.065,.097,.13)*skylight(v.world.y)+vec3f(.06,.048,.03)*f.light.w);
}

@fragment fn reflection(v:Varyings)->@location(0) vec4f{
    let dx=dpdx(v.uv);
    let dy=dpdy(v.uv);
    if(v.world.y<0.){discard;}
    let dist=distance(v.world,f.eye.xyz);
    if(v.params.x==32. && v.params.y>=2.){discard;}
    let behind=dist*v.world.y/max(.1,v.world.y-f.eye.y);
    let fog=1.-exp(-behind*.000113);
    let moving=v.params.x<10. || v.params.x==16.;
    let color=vec4f(mix(mirror_material(v,dx,dy),mist_light(),fog),select(1.,-1.,v.color.a>0. && moving));
    let fade=tile_fade(v.world.xz);
    if(fade>0.){return mix(color,mirror_background(v.clip.xy),fade);}
    return color;
}
@fragment fn surface(v:Varyings)->ScenePixel{
    let dist=distance(v.world,f.eye.xyz);
    let rgb=composite(shade(v,dist),v.clip.xy/vec2f(f.right.w,f.up.w),dist);
    let color=vec4f(rgb,0.);
    let player=v.params.x==16. || (v.params.x>=0. && v.params.x<10.);
    return ScenePixel(color,select(1.,-1.,v.color.a>0. && player)/v.clip.w);
}
