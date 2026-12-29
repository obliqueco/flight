struct FireRay {
    @builtin(position) pos:vec4f,
    @location(0) ray:vec3f,
    @location(1) @interpolate(flat) lo:vec3f,
    @location(2) @interpolate(flat) hi:vec3f,
    @location(3) @interpolate(flat) members:u32
}

fn shear(p:vec3f)->vec3f {
    let xz=p.xz-f.scene.wind*(p.y*.04);
    return vec3f(xz.x,p.y,xz.y);
}

@vertex fn fire_bounds(@builtin(vertex_index) vertex:u32,@builtin(instance_index) id:u32)->FireRay {
    let members=u32(f.scene.fire_groups[id]);
    var lo=vec3f(1e6);
    var hi=vec3f(-1e6);
    for(var bits=members;bits!=0u;bits&=bits-1u){
        let source=f.scene.flares[firstTrailingBit(bits)];
        let root=shear(source.xyz);
        let height=min(88.,source.w*23.+8.);
        let radius=22.+height*.22;
        lo=min(lo,root-vec3f(radius,0.,radius));
        hi=max(hi,root+vec3f(radius,height,radius));
    }
    var left=vec2f(1.);
    var right=vec2f(-1.);
    var furthest=0.;
    for(var i=0u;i<8u;i++){
        let p=select(lo,hi,(vec3u(i)&vec3u(1,2,4))!=vec3u(0));
        let world=p+vec3f(f.scene.wind.x,0.,f.scene.wind.y)*(.04*p.y);
        let clip=f.vp*vec4f(world,1.);
        furthest=max(furthest,clip.w);
        let ndc=clip.xy/max(.01,clip.w);
        left=min(left,ndc);
        right=max(right,ndc);
    }
    if(furthest<.5){return FireRay(vec4f(0.,0.,2.,1.),vec3f(0.),lo,hi,members);}
    let uv=mix(max(left,vec2f(-1.)),min(right,vec2f(1.)),corner(vertex)*.5+.5);
    let ray=f.look.xyz+uv.x*f.right.xyz+uv.y*f.up.xyz;
    return FireRay(vec4f(uv,0.,1.),ray,lo,hi,members);
}

fn fire_detail(o:vec3f,d:vec3f,members:u32)->vec3f {
    let across=normalize(vec2f(-d.z,d.x)+vec2f(.0001));
    var detail=vec3f(0.);
    for(var bits=members;bits!=0u;bits&=bits-1u){
        let source=f.scene.flares[firstTrailingBit(bits)];
        let offset=shear(source.xyz)-o;
        let t=max(1.,dot(offset.xz,d.xz)/max(.001,dot(d.xz,d.xz)));
        let x=dot(offset.xz,across);
        let y=d.y*t-offset.y;
        let seed=hash(floor(source.xz));
        let soot_uv=vec2f(x/28.,y/38.-1.);
        if(abs(x)<18. && y>-3. && y<31.){
            for(var i=-1;i<=1;i++){
                let k=fract(seed+.37*f32(i)+1.);
                let flame_uv=vec2f((x+6.*f32(i))/8.,y/(9.+5.*k)-.84);
                let fire=pyro(flame_uv,vec4f(k,source.w*(23.+k*10.)+k*64.,12.,1.),t);
                detail.x=max(detail.x,fire.a*sqrt(fire.r*.16));
            }
        }
        if(all(abs(soot_uv)<vec2f(1.))){
            let soot=pyro(soot_uv,vec4f(seed,source.w*11.,13.,1.),t);
            detail.y=max(detail.y,soot.a);
            detail.z=max(detail.z,soot.a*soot.b);
        }
    }
    return detail;
}

fn fuel(p:vec3f,curl:vec3f,members:u32)->vec2f {
    var mass=0.;
    var energy=0.;
    for(var bits=members;bits!=0u;bits&=bits-1u){
        let source=f.scene.flares[firstTrailingBit(bits)];
        let q=p-shear(source.xyz);
        if(q.y<0. || q.y>88.){continue;}
        let h=max(0.,q.y+curl.y*(3.+.37*q.y));
        let age=source.w-h*.055;
        let fade=smoothstep(-.12,1.18,age)*(1.-smoothstep(7.,11.,age));
        let wave=age*5.7;
        let vortex=vec2f(sin(wave),cos(wave*.69))*(1.+h*.046);
        let radial=q.xz+curl.xz*(7.+.54*h)+vortex;
        let width=14.+.125*h+2.6*sin(wave*.8)+2.2*cos(wave*.58);
        let plume=fade*saturate(1.-dot(radial,radial)/(width*width));
        mass+=plume*(1.-smoothstep(45.,82.,h))*(1.-smoothstep(76.,88.,q.y));
        energy+=plume*saturate(1.29-.044*h);
    }
    return vec2f(mass,energy);
}

@fragment fn combustion(v:FireRay)->ExhaustSample {
    let o=shear(f.eye.xyz);
    let ray=normalize(v.ray);
    let d=shear(ray);
    let inv=1./select(d,vec3f(.00001),abs(d)<vec3f(.00001));
    let a=(v.lo-o)*inv;
    let b=(v.hi-o)*inv;
    let near=max(vec3f(.55),min(a,b));
    let far=max(a,b);
    let start=max(near.x,max(near.y,near.z));
    let end=min(far.x,min(far.y,far.z));
    if(end<=start){discard;}
    let detail=fire_detail(o,d,v.members);
    let step=max(1.,(end-start)/mix(40.,14.,smoothstep(130.,800.,start)));
    var t=start+step*(.2+.6*hash(floor(v.pos.xy)));
    var first=end;
    var color=vec3f(0.);
    var transmission=1.;
    for(var i=0;i<40 && t<end;i++){
        let p=o+d*t;
        let q=(p-vec3f(0.,f.eye.w*15.,0.))*vec3f(.015,.011,.015);
        let eddy=textureSampleLevel(shapes,linear_repeat,q,0.);
        let curl=(eddy.rga-vec3f(.5,.52,.5))*1.23;
        let field=fuel(p,curl,v.members);
        if(field.x>.045){
            let flow=q*2.36+.16*eddy.brg+vec3f(0.,-.083*f.eye.w,0.);
            let billow=textureSampleLevel(shapes,linear_repeat,flow,0.);
            let lace=textureSampleLevel(shapes,linear_repeat,flow*2.83+.17*billow.grb,0.);
            let turbulence=dot(vec4f(eddy.g,eddy.r,billow.g,lace.b)-.5,vec4f(1.14,.9,.74,.47));
            let mass=field.x/(.83+.31*field.x);
            let contour=mass+.71*turbulence+.22*detail.y-.5;
            let density=smoothstep(-.035,.31,contour)*smoothstep(.065,.38,field.x);
            if(density>.005){
                let energy=min(1.08,field.y/(.59+.59*field.y));
                let heat=max(0.,energy*(.73+.96*detail.x+.92*turbulence+.97*(lace.g-.5))-.14);
                let lit=saturate(.6+.72*(eddy.r-.5)+1.1*(billow.g-.5)-.47*density);
                let soot=mix(vec3f(.009,.012,.017),vec3f(.169,.165,.158),lit*lit)*murk()+detail.z*.42;
                let red=vec3f(1.49,.076,.003)*smoothstep(.13,.68,heat);
                let gold=vec3f(2.65,.92,.049)*smoothstep(.61,1.19,heat);
                let white=vec3f(1.84,1.24,.53)*smoothstep(1.18,1.88,heat);
                let absorbed=1.-exp(-density*step*.217);
                color+=transmission*absorbed*(soot+red+gold+white);
                first=min(t,first);
                transmission*=1.-absorbed;
                if(transmission<.018){break;}
            }
        }
        t+=step;
    }
    let alpha=1.-transmission;
    if(alpha<.004){discard;}
    let clip=f.vp*vec4f(f.eye.xyz+ray*first,1.);
    return ExhaustSample(vec4f(color/alpha,alpha),clip.z/clip.w);
}
