@group(0) @binding(41) var<storage,read> water_tracks:array<vec4f>;

fn pinned_water(p:vec3f,n:vec3f,pixel:f32)->vec4f{
    let side=abs(n.x)>abs(n.y);
    let across=select(vec3f(1,0,0),vec3f(0,1,0),side);
    let uv=vec2f(dot(p,across),p.z)*31.;
    let cell=floor(uv);
    let jitter=vec2f(hash(cell),hash(cell.yx+57.3));
    let q=fract(uv)-mix(vec2f(.14),vec2f(.86),jitter);
    let radius=.017+.097*pow(hash(cell+14.4),2.);
    let aa=max(.004,17.*pixel);
    let r=length(q);
    let amount=(1.-smoothstep(radius-aa,radius+aa,r))*min(1.,radius*radius/(aa*aa));
    let slope=(across*q.x+vec3f(0.,0.,q.y))/max(r,radius);
    return vec4f(1.35*slope,1.)*amount;
}

fn airframe_water(p:vec3f,n:vec3f,pixel:f32)->vec4f{
    if(pixel>=.065){return vec4f(0.);}
    let tile=vec2u(clamp((p.xz+vec2f(8.,10.))*vec2f(4.,2.),vec2f(0.),vec2f(63.,39.)));
    let span=vec2u(water_tracks[1u+tile.x+64u*tile.y].xy);
    let shear=smoothstep(15.,135.,water_tracks[0].w);
    let aa=max(.0002,.55*pixel);
    var fine=vec4f(0.);
    if(pixel<.009 && shear<1.){
        fine=pinned_water(p,n,pixel)*(1.-smoothstep(.002,.009,pixel))*(1.-shear);
    }
    var slope=fine.xyz;
    var cover=fine.w;
    let scale=mix(.7,1.85,shear);
    let resolved=1.-smoothstep(.045,.065,pixel);
    for(var i=span.x;i<span.y;i+=2u){
        let head=water_tracks[i];
        let tail=water_tracks[i+1u];
        let path=tail.xyz-head.xyz;
        let q=p-head.xyz;
        let along=saturate(dot(q,path)/max(1e-8,dot(path,path)));
        let offset=q-along*path;
        let radius=head.w;
        let width=radius*scale*(1.-.59*along);
        let reach=max(radius,width)+aa;
        if(dot(offset,offset)>reach*reach+.025*.025){continue;}
        let height=dot(offset,n);
        if(abs(height)>=.025){continue;}
        let cross_section=offset-n*height;
        let distance_m=length(cross_section);
        let fade=tail.w*resolved*(1.-smoothstep(.005,.025,abs(height)));
        let bead=(1.-smoothstep(radius-aa,radius+aa,length(q)))*min(1.,radius*radius/(aa*aa))*(1.-.7*shear);
        let trail=(1.-smoothstep(width-aa,width+aa,distance_m))*min(1.,width/aa)*(1.-along*along)*smoothstep(.003,.031,length(path));
        slope+=fade*(1.48*bead*q/max(radius,length(q))+.96*trail*cross_section/max(width,distance_m));
        cover=max(cover,fade*max(bead,trail));
    }
    return vec4f(slope,cover);
}

fn material_mirror(p:vec3f,r:vec3f,rough:f32,sky_light:vec3f)->vec3f{
    let delta=p-f.model[3].xyz;
    if(f.scene.impact.y>0. || dot(delta,delta)>2304.){return sky_light;}
    if(f.trace>0.){
        return projected_radiance(p,r,rough,sky_light);
    }
    let inverse=transpose(mat3x3f(f.model[0].xyz,f.model[1].xyz,f.model[2].xyz));
    let o=inverse*delta;
    let d=inverse*r;
    var cover=0.;
    for(var i=0;i<2;i++){
        let radii=select(vec3f(1.5,.85,8.),vec3f(.75,.9,2.7),i==1);
        let a=(o-select(vec3f(0.),vec3f(0.,.55,-3.6),i==1))/radii;
        let b=d/radii;
        let t=max(0.,-dot(a,b)/dot(b,b));
        cover=max(cover,1.-smoothstep(.75,1.15,length(a+t*b)));
    }
    if(d.y>.02){
        let q=o+d*(-o.y/d.y);
        let x=abs(q.x);
        let wing=(1.-smoothstep(4.7,5.2,x))*smoothstep(-2.6+.75*x,-2.2+.75*x,q.z)*(1.-smoothstep(3.2,3.6,q.z));
        let tail=(1.-smoothstep(2.9,3.3,x))*smoothstep(4.+.4*x,4.4+.4*x,q.z)*(1.-smoothstep(7.2,7.6,q.z));
        cover=max(cover,max(wing,tail));
    }
    let nozzle=vec3f(max(0.,abs(o.x)-1.04),o.y,o.z-7.6);
    let miss=nozzle+max(0.,-dot(nozzle.yz,d.yz))*vec3f(0.,d.yz);
    let glow=vec3f(1.,.36,.1)*(augmentation()*3.+.12*f.scene.engine.x)*exp(-2.2*dot(miss,miss));
    return mix(sky_light,vec3f(.05,.058,.066)*skylight(p.y),.9*cover)+glow;
}
