fn reflected_finish(hit:RayHit,local:vec3f,d:vec3f,rough:f32,fold:f32,steer:f32)->vec3f {
    let basis=mat3x3f(f.model[0].xyz,f.model[1].xyz,f.model[2].xyz);
    let tri=trace_triangles[hit.triangle];
    var normal=tri.normal;
    if(steer!=0.){normal=rotate(normal,vec3f(0,1,0),steer);}
    if(fold!=0.){normal=rotate(normal,vec3f(1,0,0),fold);}
    let n=basis*faceForward(normal,d,normal);
    let finish=tri.material>>24u;
    let at=local+d*hit.distance_m;
    if(finish==3u || finish==4u){
        return hot_section(at,.055,augmentation(),finish==3u);
    }
    let point=f.model[3].xyz+basis*at;
    if(finish==6u){return vec3f(.008,.011,.019);}
    let sky=vec3f(.33,.44,.61)*sky_fill(n,point.y);
    if(finish==1u){return sky*.21;}
    let bounce=vec3f(.062,.093,.125)*skylight(point.y);
    let fill=mix(bounce,sky,.5+.5*n.y);
    var base=unpack4x8unorm(tri.material).rgb;
    if(finish==2u) {
        let footprint=.0025+rough*rough*hit.distance_m*.031;
        let lod=log2(max(1.,f32(textureDimensions(detail_maps).x)*footprint));
        base*=linear_paint(textureSampleLevel(detail_maps,linear_repeat,hit_uv(tri,hit),0,lod).rgb);
    }
    let cosine=saturate(dot(n,f.key.xyz));
    if(cosine==0.){return base*fill+.02*sky;}
    var light=direct_light(point);
    if(light*cosine>.06 && occluded(0u,at,transpose(basis)*f.key.xyz,.025,19.)){
        light=0.;
    }
    let direct=light*cosine*sun_at(point.y)*vec3f(1.68,1.34,1.12);
    return base*(fill+direct)+.02*sky;
}

fn airframe_radiance(p:vec3f,direction:vec3f,rough:f32,background:vec3f)->vec3f {
    let inverse=transpose(mat3x3f(f.model[0].xyz,f.model[1].xyz,f.model[2].xyz));
    let local=inverse*(p-f.model[3].xyz);
    let d=inverse*direction;
    let hit=trace(local,d,.025,19.);
    if(hit.triangle==NO_HIT){return background;}
    return reflected_finish(hit,local,d,rough,0.,0.);
}

fn trace_radiance(p:vec3f,direction:vec3f)->vec4f{
    let inverse=transpose(mat3x3f(f.model[0].xyz,f.model[1].xyz,f.model[2].xyz));
    let o=inverse*(p-f.model[3].xyz);
    let d=inverse*direction;
    var hit=trace(o,d,.003,58.);
    let roots=vec4u(f.scene.trace_roots);
    var normal_fold=0.;
    var steer=0.;
    if(f.scene.gear>0.){
        let fold=radians(90.)*(1.-smoothstep(1./6.,1.,f.scene.gear));
        let axis=vec3f(1,0,0);
        let nose=vec3f(0.,-.125,-4.81);
        let main=vec3f(0.,-.237,1.39);
        let lift=f.scene.struts.xyz;
        let turn=f.scene.struts.w;
        let front=rotate(rotate(o-nose,axis,fold),vec3f(0,1,0),turn)+nose-vec3f(0.,lift.x,0.);
        let steered=rotate(rotate(d,axis,fold),vec3f(0,1,0),turn);
        let aft=rotate(o-main,axis,-fold)+main-vec3f(0.,.5*(lift.y+lift.z),0.);
        let body=hit.triangle;
        hit=trace_from(roots.x,front,steered,.003,hit);
        let nose_hit=hit.triangle;
        hit=trace_from(roots.y,aft,rotate(d,axis,-fold),.003,hit);
        if(hit.triangle!=body){
            normal_fold=select(fold,-fold,hit.triangle==nose_hit);
            steer=select(0.,-turn,hit.triangle==nose_hit);
        }
    }
    if(f.scene.stations[0].w>=0.){
        let prior=hit.triangle;
        hit=trace_from(roots.z,o,d,.003,hit);
        for(var i=0u;i<4u;i++){
            let station=f.scene.stations[i];
            if(station.w>0.){
                hit=trace_from(roots.w,o-station.xyz,d,.003,hit);
            }
        }
        if(hit.triangle!=prior){normal_fold=0.;steer=0.;}
    }
    if(hit.triangle==NO_HIT){return vec4f(0.);}
    return vec4f(reflected_finish(hit,o,d,.092,normal_fold,steer),1.);
}
