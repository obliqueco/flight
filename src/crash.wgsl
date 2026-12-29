// Rough daylight on smoke and spray, which are not lit in detail.
fn murk()->vec3f{
    return min(vec3f(1.),.55*f.ambient.rgb+.45*f.light.rgb);
}

fn impact_light(color:vec3f,p:vec3f,n:vec3f)->vec3f {
    let t=f.impact.x;
    if(f.impact.w<.12){return color;}
    let delta=f.wreck.xyz+vec3f(0,3,0)-p;
    let r2=dot(delta,delta);
    if(r2>3600.){return color;}
    let flash=6.*exp(-7.*max(0.,t-.08));
    let flicker=.75+.14*sin(17.*t)+.1*sin(31.*t+1.);
    let light=(flash+flicker)*f.impact.y*smoothstep(.025,.1,t)*(.18+saturate(dot(n,normalize(delta))));
    let scorch=smoothstep(.0,.6,t)*(1.-smoothstep(12.,100.,r2));
    return color*(1.-.85*scorch)+vec3f(1.,.16,.023)*light*16./(12.+r2);
}

struct FragmentVertex {
    @builtin(position) pos:vec4f,
    @location(0) local:vec2f,
    @location(1) @interpolate(flat) info:vec4f,
    @location(2) height:f32,
}

@vertex fn fragment_bounds(@builtin(vertex_index) i:u32,@location(0) point:vec4f,
                           @location(1) axis:vec4f,@location(2) info:vec4f)->FragmentVertex {
    let center=f.model[3].xyz+point.xyz;
    let ray=normalize(center-f.eye.xyz);
    let uv=corner(i);
    if(info.z==8.){
        let world=center+point.w*vec3f(uv.x,0.,uv.y);
        return FragmentVertex(f.vp*vec4f(world,1.),uv,vec4f(info.xyz,axis.w),world.y);
    }
    if(info.z==15.){
        let edge=normalize(cross(axis.xyz,vec3f(0,1,0)));
        let world=center+uv.y*axis.xyz+uv.x*point.w*edge;
        return FragmentVertex(f.vp*vec4f(world,1.),uv,vec4f(info.xyz,axis.w),world.y);
    }
    if(info.z==2.){
        let spine=normalize(axis.xyz);
        let side=normalize(vec3f(-spine.y,spine.x,0.));
        let spin=info.x*31.+info.y*(8.+12.*info.x);
        let edge=side*cos(spin)+cross(spine,side)*sin(spin);
        let taper=1.-uv.y*(.2+.55*info.x);
        let world=center+axis.xyz*(uv.y+.23*uv.x)+edge*(point.w*uv.x*taper);
        let normal=cross(spine,edge);
        let n=faceForward(normal,ray,normal);
        let sky_fill=.1+.055*n.y;
        let glint=pow(saturate(dot(reflect(ray,n),f.key.xyz)),32.);
        let sunlight=.22*saturate(dot(n,f.key.xyz))+.28*glint;
        return FragmentVertex(f.vp*vec4f(world,1.),vec2f(sky_fill,sunlight),vec4f(info.xyz,axis.w),world.y);
    }
    let projected=axis.xyz-ray*dot(ray,axis.xyz);
    let along=normalize(projected+.00001*f.up.xyz);
    let across=cross(ray,along);
    let half_length=sqrt(dot(projected,projected)+point.w*point.w);
    let world=center+uv.y*half_length*along+uv.x*point.w*across;
    return FragmentVertex(f.vp*vec4f(world,1.),uv,vec4f(info.xyz,axis.w),world.y);
}

fn pyro_frame(cell:vec2f,grid:vec2f,frame:f32,layer:i32,lod:f32)->vec4f {
    let tile=vec2f(frame%grid.x,floor(frame/grid.x));
    let texel=textureSampleLevel(maps,linear_repeat,(tile+cell)/grid,layer,lod);
    return vec4f(16.*texel.rgb*texel.rgb*texel.rgb*texel.a,texel.a);
}

fn pyro(uv:vec2f,info:vec4f,depth:f32)->vec4f {
    let seed=info.x;
    let age=info.y;
    let kind=info.z;
    let looping=kind>=12.;
    let grid=select(vec2f(5.),vec2f(16.,8.),looping);
    let layer=select(i32(kind)-1,11,looping);
    let offset=select(0.,64.,kind==13.);
    let frame=select(min(24.,age),age%64.,looping);
    let next=select(min(24.,floor(frame)+1.),(floor(frame)+1.)%64.,looping);
    let lod=clamp(log2(depth/235.),0.,2.);
    let border=grid*(.0015*exp2(lod));
    let cell=clamp(.5+uv*vec2f(select(-.5,.5,seed<.5),-.5),border,1.-border);
    let a=pyro_frame(cell,grid,floor(frame)+offset,layer,lod);
    let b=pyro_frame(cell,grid,next+offset,layer,lod);
    let texel=mix(a,b,fract(frame));
    var radiance=texel.rgb/max(.002,texel.a);
    if(!looping){
        let core=exp(-3.*dot(uv,uv))*(1.-smoothstep(4.,13.,age));
        radiance+=vec3f(.32,.03,.003)*core;
    }
    let fade=1.-smoothstep(.91,1.,max(abs(uv.x),abs(uv.y)));
    return vec4f(radiance,texel.a*info.w*fade);
}

@fragment fn burst(v:FragmentVertex)->@location(0) vec4f {
    if(v.height<0.){discard;}
    if(v.info.z==2.){
        let metal=vec3f(.58,.76,.94)*v.local.x*f.ambient.rgb+warm*f.light.rgb*v.local.y;
        return vec4f(metal,v.info.w);
    }
    let uv=v.local;
    if(v.info.z==10. || v.info.z==11.){return pyro(uv,v.info,1./v.pos.w);}
    let r2=dot(uv,uv);
    if(r2>1.){discard;}
    let seed=v.info.x;
    let age=v.info.y;
    let kind=v.info.z;
    let opacity=v.info.w;
    if(kind==8.){
        let grain=noise(uv*14.)+.42*noise(uv*37.);
        let wave=sqrt(r2)+.052*(grain-.64);
        let rim=smoothstep(.62,.87,wave)*(1.-smoothstep(.87,.96,wave));
        let color=mix(vec3f(.47,.44,.41),vec3f(1.75,1.33,.91),saturate(1.-age*3.));
        return vec4f(color,opacity*rim*grain);
    }
    if(kind==9.){
        return vec4f(vec3f(17.,5.6,1.2),opacity*exp(-5.*r2)*(1.-r2));
    }
    if(kind==5. || kind==6.){
        let glint=pow(abs(sin(21.*age+seed*78.)),10.);
        let water=vec3f(.59,.83,1.)*murk()*(.48+glint*1.15);
        let grit=vec3f(.065+.14*seed);
        let color=select(grit,water,kind==6.);
        return vec4f(color,opacity*(.32+.58*seed)*(1.-r2)*(.72+.28*uv.y));
    }
    if(kind==1.){
        let spark=vec3f(16.,3.2,.28)*(.34+opacity);
        return vec4f(spark,opacity*(1.-r2)*(.65+.35*uv.y));
    }
    let q=vec3f(uv*vec2f(.24,.29)-vec2f(0,age*.14),age*.08)+seed*9.7;
    let a=textureSampleLevel(shapes,linear_repeat,q,0.);
    if(kind==17.){
        let fine=textureSampleLevel(shapes,linear_repeat,q*vec3f(8.,3.,2.)+.14*a.gbr,0.);
        let grain=dot(a.rgb-.5,vec3f(.53,.78,.46))+.75*(fine.g-.5);
        let body=1.-smoothstep(.03,1.,r2+grain);
        let edge=(1.-smoothstep(.58,1.,r2))*smoothstep(.02,.68,v.height);
        let mist=mix(vec3f(.38,.49,.58),vec3f(1.28,1.36,1.42),saturate(.57+.24*uv.y+grain));
        return vec4f(mist*murk(),opacity*edge*body);
    }
    let b=textureSampleLevel(shapes,linear_repeat,q*2.54+.19*a.brg,0.);
    let c=textureSampleLevel(shapes,linear_repeat,q*7.2+.17*b.gbr,0.);
    let d=textureSampleLevel(shapes,linear_repeat,q*16.3,0.);
    let grain=dot(vec4f(a.g,b.g,c.b,d.r)-.5,vec4f(.68,.43,.31,.23));
    let edge=r2+.94*grain;
    let density=(1.-smoothstep(.08,1.,edge))*(1.-smoothstep(.72,1.,r2));
    let light=clamp(.6+.26*uv.y+grain+.38*(a.r-.5),.05,1.);
    // Airborne soot and atomized fluid scatter daylight without emitting light.
    if(kind==16.){
        let soot=mix(vec3f(.006,.007,.009),vec3f(.073,.079,.086),light*light);
        let body=(1.-smoothstep(.06,1.,r2+.52*grain))*(1.-smoothstep(.68,1.,r2));
        return vec4f(soot*murk(),opacity*(1.-exp(-body*2.1)));
    }
    if(kind==14.){
        let soot=mix(vec3f(.009,.012,.018),vec3f(.18,.169,.16),light*light);
        let ember=vec3f(.36,.051,.006)*exp(-3.8*age)*(1.-uv.y);
        return vec4f(soot+ember,opacity*(1.-exp(-density*1.76)));
    }
    if(kind==7. || kind==15.){
        let color=mix(vec3f(.17,.22,.3),vec3f(1.09,1.01,.89),light);
        let body=(1.-smoothstep(.09,.95,r2+.55*grain))*(1.-smoothstep(.71,1.,r2));
        return vec4f(color,opacity*(body*.84+.16*(1.-r2)));
    }
    if(kind==4.){
        return vec4f(mix(vec3f(.095,.065,.04),vec3f(.54,.39,.24),light),density*opacity);
    }
    let heat=.94-.98*edge-.94*age+.6*(b.b-.5)+.34*(seed-.5);
    let fire=smoothstep(.14,.66,heat);
    let flame=mix(vec3f(.87,.037,.003),vec3f(5.8,.85,.048),fire)
        +vec3f(6.,3.5,.94)*smoothstep(.72,1.2,heat);
    let smoke=mix(vec3f(.008,.009,.012),vec3f(.155,.14,.13),light*light);
    let col=mix(smoke,flame,smoothstep(.02,.48,heat));
    return vec4f(col,opacity*(1.-exp(-density*2.6)));
}
