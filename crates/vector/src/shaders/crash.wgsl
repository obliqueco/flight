// Rough daylight on smoke and spray, which are not lit in detail.
fn murk()->vec3f{
    return min(vec3f(1.),.55*f.ambient.rgb+.45*f.light.rgb);
}

fn skid_at(world:vec3f)->vec4f {
    let p=world-f.model[3].xyz;
    let along=dot(p.xz,f.scene.scar.xy);
    var hi=u32(f.scene.scar.z)-1u;
    let clear=vec4f(1e4,along,1e4,-1.);
    if(along< -16. || along>dot(f.scene.skid[hi].xz,f.scene.scar.xy)+16.){return clear;}
    var lo=0u;
    while(hi>lo+1u){
        let mid=(lo+hi)/2u;
        if(dot(f.scene.skid[mid].xz,f.scene.scar.xy)<along){lo=mid;}else{hi=mid;}
    }
    let a=f.scene.skid[lo];
    let b=f.scene.skid[hi];
    let ab=b.xz-a.xz;
    let len2=dot(ab,ab);
    var u=saturate(dot(p.xz-a.xz,ab)/max(.001,len2));
    if(len2>225.){u=step(.5,u);}
    let hit=mix(a,b,u);
    if(abs(hit.y-p.y)>3.){return clear;}
    let offset=p.xz-hit.xz;
    return vec4f(dot(offset,vec2f(-f.scene.scar.y,f.scene.scar.x)),along,length(offset),f.scene.impact.x-hit.w);
}

fn scar_surface(color:vec3f,world:vec3f,paved:f32)->vec3f {
    let track=skid_at(world);
    if(track.z>16. || track.w<0.){return color;}
    let d=f.scene.impact.w;
    let t=track.w;
    let uv=track.xy;
    let clump=noise(uv*.63)+.48*noise(uv*2.7)+.26*noise(uv*11.);
    let cut=noise(uv*vec2f(9.,.31))+.46*noise(uv*vec2f(29.,1.5));
    let crash=1.-smoothstep(0.,6.+8.*d,length(uv));
    let width=1.25+1.35*d+crash*(.8+3.*d);
    let dist=track.z+(clump-.85)*1.43+(cut-.72)*.51;
    let rut=1.-smoothstep(width*.72,width+.45,dist);
    let ridge=1.-smoothstep(.0,.83,abs(dist-width-.45));
    let slashes=smoothstep(.68,1.2,cut)*(1.-smoothstep(2.,5.+2.*d,dist));
    let side=sign(uv.x)*dot(f.key.xz,vec2f(-f.scene.scar.y,f.scene.scar.x));
    let sun=.34+.66*murk();
    let soil=vec3f(.119,.063,.028)*(.28+clump*cut)*sun;
    let asphalt=color*(.19+.32*cut)+vec3f(.009,.007,.005);
    var base=mix(color,mix(soil,asphalt,paved),max(rut,slashes));
    base=mix(base,soil*(1.34+side*.62+clump*.41),ridge*(1.-paved));
    base*=1.-.71*slashes;
    let spread=f.scene.scar.w*smoothstep(.05,1.1,t);
    let spill=clump*.95+noise(uv*.22)+.47*cut;
    let burn=1.-smoothstep(1.,3.2,dist-(spill-.8)*4.3*spread-crash*3.);
    let soot=burn*saturate(1.45*spread)*(.38+.62*smoothstep(.62,1.84,spill));
    let charred=base*(.036+.12*clump)+vec3f(.005,.004,.003)*cut;
    let coal=smoothstep(1.13,1.45,clump)*smoothstep(.62,.96,cut);
    let hot=coal*soot*exp(-.23*t)*(.76+.24*sin(9.*t+uv.y));
    return mix(base,charred,soot)+vec3f(.72,.064,.006)*hot;
}

fn impact_light(color:vec3f,p:vec3f,n:vec3f)->vec3f {
    let t=f.scene.impact.x;
    if(f.scene.scar.w<=0.){return color;}
    let delta=f.scene.wreck.xyz+vec3f(0,2,0)-p;
    let start=vec3f(f.scene.wreck.x*.68,3.+f.scene.wreck.y*.68,f.scene.wreck.z*.68)-p;
    let r2=dot(delta,delta);
    let first=dot(start,start);
    if(min(r2,first)>3600.){return color;}
    let flash=8.*exp(-4.6*max(0.,t-.24))*smoothstep(.12,.23,t);
    let flicker=1.+.18*sin(17.*t)+.12*sin(31.*t+1.)+.08*sin(49.*t);
    let blaze=flicker*smoothstep(.14,.46,t)*(1.-smoothstep(13.,20.,t));
    let glow=blaze*(.15+saturate(dot(n,normalize(delta))))*24./(13.+r2);
    let light=flash*(.12+saturate(dot(n,normalize(start))))*70./(48.+first);
    return color+vec3f(1.,.194,.025)*f.scene.scar.w*(glow+light);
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
    if(info.z==20.){
        let end=f.model[3].xyz+axis.xyz;
        let across=normalize(vec3f(center.z-end.z,0.,end.x-center.x));
        let crest=uv.y>0.;
        let slope=select(info.y*(.56+point.w),0.,crest);
        let profile=select(-.055,point.w*select(.55,1.,uv.x>0.),crest);
        let world=select(center,end,uv.x>0.)+across*slope+vec3f(0.,profile,0.);
        let sun=.47+.28*dot(f.key.xyz,across)*info.y;
        return FragmentVertex(f.vp*vec4f(world,1.),uv,vec4f(info.x,sun,20.,1.),world.y);
    }
    if(info.z==18.){
        let end=uv.x>0.;
        let crest=f.model[3].xyz+select(point.xyz,axis.xyz,end);
        let age=select(point.w,axis.w,end);
        let edge=select(0.,1.,uv.y>0.);
        let outward=sign(info.w)*vec3f(f.model[0].x,0.,f.model[0].z);
        let lean=select(.67,.61,abs(info.w)>1.);
        let foot=crest.xz-outward.xz*crest.y*lean;
        let base=vec3f(foot.x,disturbed_level(foot)-.08,foot.y);
        let tip=base+outward*crest.y*lean+vec3f(0.,crest.y*1.17,0.);
        let world=select(base,tip,uv.y>0.);
        return FragmentVertex(f.vp*vec4f(world,1.),vec2f(age,edge),vec4f(0.,0.,18.,info.w),select(info.x,info.y,end));
    }
    if(info.z==8.){
        let world=center+point.w*vec3f(uv.x,0.,uv.y);
        return FragmentVertex(f.vp*vec4f(world,1.),uv,vec4f(info.xyz,axis.w),world.y);
    }
    if(info.z==15.){
        let edge=normalize(cross(axis.xyz,vec3f(0,1,0)));
        let world=center+uv.y*axis.xyz+uv.x*point.w*edge;
        return FragmentVertex(f.vp*vec4f(world,1.),uv,vec4f(info.xyz,axis.w),world.y);
    }
    if(info.z==2. || info.z==19.){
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
    var height=world.y;
    if(info.z==21. || info.z==17. || (info.z==6. && center.y<3.)){
        height-=disturbed_level(center.xz);
    }
    return FragmentVertex(f.vp*vec4f(world,1.),uv,vec4f(info.xyz,axis.w),height);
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

fn spray_light(fill:f32,edge:f32)->vec3f{
    let back=pow(saturate(dot(f.look.xyz,f.key.xyz)),6.);
    let diffuse=skylight(0.)*vec3f(.35,.45,.56);
    let directional=f.light.rgb*(1.-.72*gloom(0.))*(.43+.29*fill+.54*back*edge);
    return (diffuse+directional)*(.48+.66*fill);
}

fn atomized_spray(uv:vec2f,seed:f32,age:f32,opacity:f32,height:f32,depth:f32)->vec4f{
    let q=uv*vec2f(.31,.234)+seed*vec2f(3.76,1.14)-vec2f(.012,.034)*age;
    let lod=log2(max(1.,depth*.092/(1.+age*3.)));
    let a=textureSampleLevel(maps,linear_repeat,q,22,lod);
    let b=textureSampleLevel(maps,linear_repeat,q.yx*2.7+.051*a.rb+age*.024,22,lod+1.4);
    let grain=1.42*(a.b-.5)+.64*(b.b-.5)+.35*(b.r-.5);
    let r2=dot(uv,uv);
    let rim=1.-smoothstep(.3,1.,r2);
    let spine=uv.x+.16*uv.y*(seed-.5);
    let profile=spine*spine*(1.+.61*uv.y)+.84*uv.y*uv.y;
    let body=1.-smoothstep(-.25,.96,profile+grain*1.18);
    let scatter=saturate(.56+.25*uv.y+.53*grain);
    let alpha=opacity*rim*body*smoothstep(.01,.94,height);
    return vec4f(spray_light(scatter,r2),saturate(alpha*.34));
}

@fragment fn burst(v:FragmentVertex)->@location(0) vec4f {
    if(v.info.z==18.){
        let age=v.local.x;
        let lift=v.local.y;
        let depth=1./v.pos.w;
        let phase=vec2f((age-f.eye.w)*3.4-.06*lift,lift*.21-age*.29)+v.info.w*3.2;
        let lod=log2(max(1.,depth*.031));
        let billow=textureSampleLevel(maps,linear_repeat,phase,22,lod);
        let fine=textureSampleLevel(maps,linear_repeat,phase*vec2f(6.1,2.4)+.078*billow.br-.17*age,22,lod+2.);
        let strand=1.16*(fine.b-.5)+.55*(fine.r-.5)+.48*(billow.r-.5);
        let plume=lift+.68*(billow.b-.5)+.52*strand;
        let shape=smoothstep(0.,.21,lift)*(1.-smoothstep(.62,1.,lift));
        let veil=(1.-smoothstep(.22,.92,plume))*shape;
        let edge=smoothstep(.006,.083,age)*smoothstep(1.,5.,depth);
        let scatter=saturate(.35+.34*lift+.49*strand+.3*(billow.b-.5));
        let opacity=veil*edge*v.height*saturate(.54+.97*strand);
        return vec4f(spray_light(scatter,lift),saturate(opacity));
    }
    if(v.height<0.){discard;}
    if(v.info.z==20.){
        let uv=v.local;
        let dirt=noise(uv*vec2f(9.,3.)+v.info.x*75.)+.52*noise(uv*vec2f(28.,12.));
        let edge=1.-smoothstep(.33,1.,abs(uv.x)+.32*(dirt-.8));
        let tint=vec3f(.137,.073,.036)*(.52+.42*uv.y)*(.36+dirt)*v.info.y;
        return vec4f(tint*murk(),edge);
    }
    if(v.info.z==19.){
        let soil=vec3f(.165,.089,.042)*(v.local.x*2.+v.local.y)*murk();
        return vec4f(soil,v.info.w);
    }
    if(v.info.z==2.){
        let metal=vec3f(.58,.76,.94)*v.local.x*f.ambient.rgb+warm*f.light.rgb*v.local.y;
        return vec4f(metal,v.info.w);
    }
    let uv=v.local;
    if(v.info.z>=10. && v.info.z<=13.){
        let sample=pyro(uv,v.info,1./v.pos.w);
        if(v.info.z==12.){
            let fuel=vec3f(.67,.45,.31)*sample.rgb;
            let edge=noise(uv*vec2f(8.,3.)-vec2f(v.info.x,v.info.y*.07));
            return vec4f(fuel,sample.a*smoothstep(-.74,-.16,uv.y+.42*(edge-.5)));
        }
        return sample;
    }
    let r2=dot(uv,uv);
    if(r2>1.){discard;}
    let seed=v.info.x;
    let age=v.info.y;
    let kind=v.info.z;
    let opacity=v.info.w;
    if(kind==21.){
        return atomized_spray(uv,seed,age,opacity,v.height,1./v.pos.w);
    }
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
        let grain=dot(a.rgb-.5,vec3f(.53,.78,.46))+1.2*(fine.g-.5);
        let taper=1.-.32*uv.y;
        let body=1.-smoothstep(.02,1.,uv.x*uv.x*taper*taper+uv.y*uv.y+grain);
        let edge=(1.-smoothstep(.58,1.,r2))*smoothstep(.02,.68,v.height);
        let mist=mix(vec3f(.38,.49,.58),vec3f(1.28,1.36,1.42),saturate(.57+.24*uv.y+.6*grain));
        let drops=hash(floor(uv*vec2f(108.,80.)+seed*448.));
        let flecks=smoothstep(.79,.99,drops)*smoothstep(-.75,.6,uv.y);
        return vec4f(mist*murk(),opacity*edge*(body*(.37+1.4*drops*drops)+.56*flecks));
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
