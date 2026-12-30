struct Chop {
    tilt:vec2f,
    drift:vec2f,
    windrow:f32,
    breaking:f32,
}

fn surface_chop(p:vec2f,basin:Waterway,sea:f32,pixel:f32,footprint:f32,dist:f32)->Chop{
    let near=1.-smoothstep(.19,1.64,footprint);
    let middle=1.-smoothstep(.85,6.2,footprint);
    let far=(1.-smoothstep(9.,95.,footprint))*(1.-smoothstep(4700.,12000.,dist));
    if(far<=0.){return Chop();}
    let drift=f.scene.water_motion.xy;
    let wind_uv=p-.117*drift;
    let field=textureSampleLevel(maps,linear_repeat,wind_uv*(vec2f(12.,9.)/period),22,5.);
    let warp=clamp((field.br-.5)*vec2f(1.42,2.07),vec2f(-.5),vec2f(.5));
    let gust=smoothstep(-.49,.5,warp.x-.62*warp.y);
    let bands=textureSampleLevel(maps,linear_repeat,(wind_uv+warp*23.)*(vec2f(37.,8.)/period),22,5.);
    let streak=clamp(1.57*(bands.b-.5),-.5,.5);
    let strength=mix(.51,1.,basin.ocean)*(.58+.75*gust+.29*streak);
    let lod=log2(max(.001,footprint)*256.);
    let spread=.42*max(0.,footprint-pixel);
    let centre=p+warp*16.;
    let band=log2(max(.001,max(pixel,.44*footprint))*256.);
    var w=vec2f(0.);
    if(spread<.09){
        w=wave_sample(centre,20.,band).xy;
    }else{
        let axis=(p-f.eye.xz)*spread/max(.1,dist);
        w=.5*(wave_sample(centre-axis,20.,band).xy+wave_sample(centre+axis,20.,band).xy);
    }
    var slope=w*((.18+.13*sea)*far*basin.ocean);
    slope+=vec2f(streak,warp.x)*(.064+.045*sea)*smoothstep(1.,17.,footprint)*far;
    let q=p+warp*11.+w*1.4;
    var cap=0.;
    var chop=vec2f(0.);
    if(middle>0.){
        chop=wave_sample(q,138.,lod-.48).zw;
        slope+=chop*(.235+.13*sea)*middle*strength;
        let roll=dot(w+.65*chop,vec2f(-.59,.81));
        cap=smoothstep(.16,.39,roll)*smoothstep(.17,.44,length(w-chop))*middle*strength;
    }
    if(near>0.){
        let turn=mat2x2f(.8,.6,-.6,.8);
        let fine=transpose(turn)*wave_sample(turn*(q+.69*w),545.,lod-.45).zw;
        slope+=fine*(.185+.045*sea)*near*strength;
        if(footprint<.34){
            let capillary=wave_sample(p+.22*chop-.025*drift,1723.,lod-.25).zw;
            let gusts=.49+.51*gust;
            slope+=capillary*(.117+.069*sea)*gusts*(1.-smoothstep(.042,.34,footprint));
            if(footprint<.058){
                let micro=wave_sample(turn*(p+.064*capillary)-.014*drift,5520.,lod).zw;
                let ripple=.046+.084*smoothstep(.35,6.5,f.storm.y);
                slope+=transpose(turn)*micro*ripple*gusts*(1.-smoothstep(.007,.058,footprint));
            }
        }
        if(basin.ocean<1.){
            let breeze=vec2f(p.x-.38*p.y,p.y+.38*p.x)-.056*drift;
            let lines=wave_sample(breeze*vec2f(.41,1.15)+.11*chop,450.,lod).zw;
            let ripple=vec2f(.41*lines.x+.38*lines.y,lines.y-.16*lines.x);
            slope+=ripple*(1.-basin.ocean)*near*(.107+.19*gust+.088*sea);
        }
        if(basin.stream>0.){
            let flow=channel_uv(p,basin);
            let filaments=wave_sample(flow*vec2f(.51,1.72)+.24*chop,341.,lod).zw;
            let eddy=vec2f(.51*filaments.x-basin.bend*filaments.y,filaments.y);
            slope+=eddy*basin.stream*near*(.23+.18*gust);
        }
    }
    return Chop(slope,chop+w,streak*far,cap);
}
