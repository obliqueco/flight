@compute @workgroup_size(8,8)
fn integrate_waves(@builtin(global_invocation_id) id:vec3u) {
    let cell=vec2i(id.xy);
    let old=cell+vec2i(wave_step.shift);
    let size=vec2i(textureDimensions(water_read));
    let center=water_load(old);
    let pos=wave_step.origin+vec2f(cell);
    let world=pos+period*round((f.eye.xz-pos)/period);
    var wet=center.a;
    if(any(old<vec2i(0)) || any(old>=size)){
        let depth=textureSampleLevel(relief,linear_repeat,world/period+.50048828125,0.).r*127.5-24.+subsidence(world);
        wet=saturate(depth/8.);
    }
    let edge=min(cell,size-1-cell);
    let margin=min(edge.x,edge.y);
    if(wet<=0. || margin==0){
        textureStore(water_write,cell,vec4f(0.,0.,0.,wet));
        return;
    }
    let dt=wave_step.dt;
    var kick=water_kick(vec2f(cell));
    if(dt==0.){
        let v=center.g+kick*smoothstep(0.,.18,wet);
        textureStore(water_write,cell,vec4f(center.r,v,center.b,wet));
        return;
    }
    let left=water_flux(old+vec2i(-1,0),center);
    let right=water_flux(old+vec2i(1,0),center);
    let down=water_flux(old+vec2i(0,-1),center);
    let up=water_flux(old+vec2i(0,1),center);
    let diagonal=water_flux(old+vec2i(-1,-1),center)+water_flux(old+vec2i(-1,1),center)
        +water_flux(old+vec2i(1,-1),center)+water_flux(old+vec2i(1,1),center);
    let cardinal=left+right+down+up;
    let lap=(4.*cardinal.xy+diagonal.xy)/6.;
    var spray=0.;
    if(wave_step.jets[0].z+wave_step.jets[1].z>0.){
        let span=length(wave_step.motion);
        let forward=wave_step.motion/max(.001,span);
        let wash=exhaust_wash(vec2f(cell),wave_step.jets[0],forward,span)
            +exhaust_wash(vec2f(cell),wave_step.jets[1],forward,span);
        kick+=wash.x;
        spray=wash.y;
    }
    let sponge=1.-smoothstep(0.,18.,f32(margin));
    let shallow=1.-smoothstep(0.,.38,wet);
    let keep=(1.-.38*sponge)*(1.-dt*shallow*1.65);
    let v=(center.g+dt*(81.*lap.x+1.29*lap.y-.69*center.g)+kick*smoothstep(0.,.18,wet))*keep;
    let h=clamp((center.r+dt*v)*keep,-6.,6.);
    let normal=.5*vec2f(left.x-right.x,down.x-up.x);
    let slope=length(normal);
    let breaking=smoothstep(.19,.8,slope+.035*abs(v));
    let aeration=max(breaking,.46*smoothstep(.05,.15,slope+.01*abs(v)));
    var bubbles=center.b;
    if(center.b+cardinal.z+diagonal.z>.0001){
        let basin=waterway(world);
        let current=2.1*basin.stream*vec2f(1.,basin.bend);
        let flow=current+.033*f.front.zw+clamp(v,-4.,4.)*normal;
        let uv=(vec2f(old)+.5-clamp(flow*dt,vec2f(-.75),vec2f(.75)))/vec2f(size);
        if(all(uv>vec2f(.003)) && all(uv<vec2f(.997))){
            bubbles=textureSampleLevel(water_read,linear_repeat,uv,0.).b;
        }
    }
    let foam=min(1.,max(bubbles*(1.-dt*.91),aeration)+spray)*keep;
    textureStore(water_write,cell,vec4f(h,v,foam,wet));
}
