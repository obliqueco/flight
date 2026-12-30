fn talus_cover(p:vec3f,slope:vec2f)->f32{
    let grade=length(slope);
    if(grade<=.12 || grade>=1.04 || p.y>=1050.){return 0.;}
    let uphill=-slope/(grade*period);
    let uv=p.xz/period+.50048828125;
    let foot=relief_height(uv+32.*uphill);
    let rim=relief_height(uv+112.*uphill);
    return smoothstep(.74,1.25,(rim-foot)/80.)*smoothstep(.12,.42,grade)
        *(1.-smoothstep(.73,1.04,grade))*smoothstep(38.,95.,p.y);
}

fn hillslope(v:Ground,n:vec3f,view:vec3f,dist:f32,beam:f32,px:vec3f,py:vec3f)->vec3f{
    let p=v.local;
    let d=dist/f.scenery_scale;
    let footprint=max(length(px),length(py));
    let near=(1.-smoothstep(1150.,3200.,d))*(1.-smoothstep(5.,20.,footprint));
    let mountain=near*smoothstep(35.,105.,p.y)*(1.-smoothstep(.93,.998,n.y));
    let fold=v.habitat.b-.5;
    var normal=n;
    var region=v.habitat;
    var stone=vec3f(1.);
    var debris=0.;
    if(mountain>0. && f.eye.y>=0.){
        let cut=vec2f(.53,-.86);
        let wall=p.xz+cut*p.y;
        let veins=noise(wall*.043+fold*2.)-.5;
        let fall=talus_cover(p,n.xz/max(.001,n.y));
        debris=near*smoothstep(.07,.76,fall*(1.+.46*veins))*(1.-smoothstep(640.,905.,p.y));
        if(n.y<.98){
            let bedding=vec2f(dot(p.xz,vec2f(.63,.78)),p.y+.12*p.x-.08*p.z);
            let ledge=noise(bedding*vec2f(.009,.084)+fold*3.+veins*.38);
            let cliff=mountain*(1.-smoothstep(.62,.89,n.y+.17*fold+.16*veins+.11*(ledge-.5)));
            let face=detail_scan(wall+fold*19.,16,px.xz+cut*px.y,py.xz+cut*py.y,158.);
            let cracks=clamp(face.z+.36*veins+.35*(ledge-.5),-.7,.7);
            let facet=normalize(cross(py,px));
            let tilt=vec3f(face.x,-.28+face.y*.46,face.y);
            normal=normalize(n+cliff*(.46*(facet*sign(dot(n,facet))-n)+.49*tilt));
            region.g*=1.-cliff;
            let oxide=smoothstep(.49,.83,ledge+.31*fold+.18*cracks);
            let tint=mix(vec3f(.69,.77,.88),vec3f(1.23,1.03,.8),oxide);
            let snowline=1.-smoothstep(705.,910.,p.y+n.z*85.);
            stone=mix(stone,tint*(1.+.67*cracks),cliff*mix(.33,1.,snowline));
        }
    }
    var col=stone*landscape(p,normal,view,dist,beam,px,py,region,v.horizon);
    if(debris>.001){
        let blocks=detail_scan(p.xz,17,px.xz,py.xz,93.);
        let chips=detail_scan(p.zx,17,px.zx,py.zx,11.);
        let shards=detail_scan(p.xz,17,px.xz,py.xz,2.7);
        let grit=blocks.z+.58*chips.z+.51*shards.z;
        let tilt=blocks.xy+.63*chips.yx+.5*shards.xy;
        let loose=normalize(n+vec3f(tilt.x,0.,tilt.y)*.75);
        let gravel=mix(vec3f(.139,.13,.116),vec3f(.31,.28,.235),saturate(.42+grit+.48*fold));
        let lit=land_light(gravel*clamp(.94+.69*grit,.32,1.6),loose,beam,p.y);
        let dust=smoothstep(.08,.75,debris+.36*grit);
        col=mix(col,lit*(.71+.29*v.horizon.x)*(1.-.39*f.sky.z),debris*dust*.9);
    }
    return col;
}
