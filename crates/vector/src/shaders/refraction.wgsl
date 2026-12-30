fn water_fresnel(cosine:f32)->f32{
    let eta=.7502;
    let through=sqrt(1.-eta*eta*(1.-cosine*cosine));
    let a=(eta*cosine-through)/(eta*cosine+through);
    let b=(cosine-eta*through)/(cosine+eta*through);
    return .5*(a*a+b*b);
}

fn sun_glitter(view:vec3f,n:vec3f,roughness:f32,pixel:f32,fresnel:f32)->f32{
    let light=f.key.xyz;
    let nl=saturate(dot(n,light));
    let nv=saturate(dot(n,view));
    if(nl<=0. || nv<=0.){return 0.;}
    let halfway=normalize(view+light);
    let nh=saturate(dot(n,halfway));
    let spread=.0031+.047*roughness+.018*smoothstep(.009,.115,pixel);
    let a2=spread*spread;
    let width=1.+(a2-1.)*nh*nh;
    let density=a2*(.14+1.72*a2/width)/(3.14159265*width*width);
    let mask=nl*mix(nv,1.,spread)+nv*mix(nl,1.,spread);
    return min(29.,.21*nl*fresnel*density/max(.002,mask));
}

fn bed_path(p:vec3f,ray:vec3f,depth:f32,drop:f32)->f32{
    let vertical=max(.45,-ray.y);
    var t=depth/vertical;
    var previous=0.;
    var residual=depth;
    for(var i=0;i<3;i++){
        let uv=(p.xz+ray.xz*t)/period+.50048828125;
        let bed=textureSampleLevel(relief,linear_repeat,uv,0.).r*127.5-24.+drop;
        let gap=p.y-vertical*t+bed;
        let rate=clamp((residual-gap)/max(.001,abs(t-previous))*sign(t-previous),.4,1.75);
        previous=t;
        residual=gap;
        t=clamp(t+gap/rate,0.,min(depth*3.,45.));
        if(abs(gap)<.035){break;}
    }
    return t;
}

fn seabed(p:vec2f,sand:f32,stream:f32,pixel:f32)->vec3f{
    let lod=log2(max(1.,pixel*114.));
    let rocks=material(p*(1821./period),6,lod);
    let grain=textureSampleLevel(maps,linear_repeat,p.yx*(5669./period),19,lod+1.64).rgb;
    let mottling=sea_noise(p,vec2f(716.));
    let gravel=mix(vec3f(.165,.101,.054),vec3f(.52,.416,.271),grain.b);
    let patches=smoothstep(.23,.73,mottling+.32*rocks.normal.x+.25*(grain.g-.5));
    let silt=saturate(.76*sand+.43*patches-.48*stream);
    let occlusion=.46+.54*rocks.arm.r;
    let facet=clamp(.84+.56*dot(rocks.normal.xy+grain.xy-.5,f.key.xz),.31,1.3);
    let pebbles=mix(rocks.base*vec3f(2.97,2.48,2.24),gravel,.24+.21*patches);
    let bed=mix(pebbles,gravel*vec3f(1.3,1.32,1.36),silt);
    return bed*occlusion*facet*(.42+1.19*grain.b);
}

fn caustics(p:vec2f,path:f32,pixel:f32,light:f32)->f32{
    let visible=light*smoothstep(.04,.68,path)*(1.-smoothstep(3.5,16.,path))*(1.-smoothstep(.053,.4,pixel));
    if(visible<=0.){return 1.;}
    let lod=log2(max(.001,pixel)*256.);
    let a=wave_sample(p,155.,lod).zw;
    let b=wave_sample(p.yx+1.9*a,501.,lod).wz;
    let warp=a+.44*b;
    let band=abs(warp+vec2f(.07,-.052));
    let ropes=1.-smoothstep(.002,.048+.13*pixel,min(band.x,band.y));
    let focus=ropes*(.24+.94*smoothstep(-.28,.3,a.y-b.x));
    return 1.+visible*(1.46*focus-.21+.52*warp.x);
}

fn transmitted_water(body:vec3f,point:vec3f,d:vec3f,n:vec3f,basin:Waterway,
                     depth:f32,drop:f32,sand:f32,pixel:f32,light:f32)->vec3f{
    let reach=24.+12.*basin.ocean;
    let clarity=(1.-smoothstep(.69*reach,reach,depth))*(1.-smoothstep(.86,4.8,pixel));
    if(clarity<=.001){return body;}
    let ray=refract(d,n,.7502);
    let path=bed_path(point,ray,max(0.,depth),drop);
    let floor_uv=point.xz+ray.xz*path;
    let pixel_m=max(pixel,.0015*path);
    let sun_ray=refract(-f.key.xyz,vec3f(0.,1.,0.),.7502);
    let fresh=mix(vec3f(.231,.116,.124),vec3f(.178,.129,.136),basin.stream);
    let extinction=mix(fresh,vec3f(.294,.104,.072),basin.ocean);
    let transmission=exp(-extinction*(path+.45*max(0.,depth)/max(.6,-sun_ray.y)));
    if(max(transmission.g,transmission.b)*clarity<.009){return body;}
    let bed=seabed(floor_uv,sand,basin.stream,pixel_m);
    let focus=caustics(floor_uv-sun_ray.xz*(path*ray.y/sun_ray.y),path,pixel_m,light);
    return mix(body,bed*focus,transmission*clarity);
}
