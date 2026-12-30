fn disturb_tree(point:vec3f,color:vec3f,origin:vec3f,seed:f32)->Crown{
    var p=point;
    var tint=color;
    var heat=0.;
    if(f.scene.scar.z>0.){
        let hit=skid_at(origin);
        let fall=smoothstep(0.,.48+seed*.32,hit.w)*(1.-smoothstep(3.,6.+seed,hit.z));
        let axis=vec3f(f.scene.scar.y,0.,-f.scene.scar.x);
        p=origin+rotate(p-origin,axis,fall*1.47);
        let burn=smoothstep(.1,2.+seed,hit.w)*(1.-smoothstep(4.,11.,hit.z))*f.scene.scar.w;
        tint*=1.-.94*burn;
        heat=burn*(1.-smoothstep(7.,15.+seed*4.,hit.w))*(1.-.85*f.sky.z);
    }
    return Crown(p,tint,heat);
}

fn ground_clearance(p:vec2f)->f32{
    let field=p+f.region-vec2f(f.scene.field.x,0.);
    var verge=100.;
    if(abs(field.x)<240. && abs(field.y)<f.scene.field.y+116.){
        verge=pavement_distance(field);
    }
    return verge;
}

fn cut_grass(root:vec3f,seed:f32)->bool{
    if(root.y>38.){
        let slope=textureSampleLevel(elevation,linear_repeat,root.xz/period+.50048828125,0.).ba*255.-128.;
        if(talus_cover(root,slope/64.)>seed*.8){return true;}
    }
    if(f.scene.scar.z>0.){
        let hit=skid_at(root);
        if(hit.z<1.4+seed*1.75+f.scene.scar.w*smoothstep(.1,1.8,hit.w)*3.2){return true;}
    }
    return false;
}
