fn foam_map(p:vec2f,cycles:f32,pixel:f32)->vec3f{
    let scale=cycles/period;
    let lod=log2(max(1.,pixel*scale*1024.));
    return textureSampleLevel(maps,linear_repeat,p*scale,22,lod).rgb;
}

fn breaker_foam(p:vec2f,shore:f32,wave:Breaker,normal:vec2f,pixel:f32)->vec3f{
    let surge=normal*(1.6*sin(wave.phase-.5)+.48*sin(2.*wave.phase));
    let q=p+surge-.018*f.scene.water_motion.xy;
    let pool=foam_map(q,239.,pixel);
    let tear=foam_map(q.yx+pool.rb*.73,1222.,pixel);
    let ragged=.74*(pool.b-.5)+.36*(tear.b-.5)+.17*(tear.r-.5);
    let phase=wave.phase+ragged;
    let lip=smoothstep(.84,.985,cos(phase+.1));
    let tail=smoothstep(-.71,.96,cos(phase-1.52));
    let curl=smoothstep(.08,.7,wave.energy+.44*(pool.b-.5));
    let broken=curl*(lip*(.61+.35*tear.b)+tail*(.13+.38*pool.r+.31*tear.r));
    let runup=smoothstep(.024,.41,wave.height+.22*ragged);
    let wash=(.22+.49*runup)*(.58+.43*pool.r+.29*tear.b);
    let mass=mix(wash,broken,smoothstep(-1.,6.,shore));
    return vec3f(surge,mix(mass,.14*wave.energy,smoothstep(1.8,8.,pixel)));
}

fn stream_foam(q:vec2f,basin:Waterway,depth:f32,pixel:f32)->f32{
    let riffle=1.-smoothstep(1.,5.5,depth);
    let edge=smoothstep(27.,55.,abs(basin.lateral));
    let eddy=foam_map(q*vec2f(.46,1.),683.,pixel);
    let head=smoothstep(.57,.91,eddy.b+.12*(eddy.r-.5));
    return basin.stream*(.059+.16*edge+.25*riffle)*head*smoothstep(.01,.36,depth);
}

fn aerated_water(water:vec3f,q:vec2f,mass:f32,pixel:f32,light:f32,n:vec3f)->vec3f{
    if(mass<.009){return water;}
    let time=f.eye.w;
    let curl=foam_map(q,769.,pixel);
    let warp=(curl.rb-.5)*.18;
    let froth=foam_map(q.yx+warp+vec2f(-.031,.049)*time,2851.,pixel);
    let lace=.51*curl.r+.18*curl.b+.28*froth.r+.03*froth.g;
    var flecks=.5;
    if(pixel<.084){
        let small=foam_map(q+warp*.42+.036*(froth.rb-.5)-vec2f(.024,.031)*time,7741.,pixel);
        flecks=.52*small.g+.26*small.r+.22*froth.g;
    }
    let churn=.55*(curl.b-.5)+.38*(froth.b-.5);
    let density=mass*(1.-.37*mass+churn)+1.59*(lace-.5)+.71*(flecks-.5);
    let coverage=smoothstep(.23,.69,density)*smoothstep(.015,.3,mass);
    let visible=mix(coverage,mass*.63,smoothstep(.08,1.8,pixel));
    let scatter=surf_light(light);
    let fringe=vec3f(.32,.76,.81)*scatter;
    let frothy=mix(water,fringe,.23*mass*smoothstep(.06,.74,lace));
    let shadow=.61+.28*saturate(dot(n,f.key.xyz))+.17*saturate(density);
    let texture=shadow+.64*(flecks-.5)+.29*(froth.b-.5)+.18*(curl.r-.5);
    return mix(frothy,scatter*texture,visible);
}
