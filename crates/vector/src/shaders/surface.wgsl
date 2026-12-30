fn water_surface(d:vec3f,dist:f32,water_point:vec3f,state:vec3f)->vec3f{
    let p=water_point.xz;
    let basin=waterway(p);
    let uv=p/period+.50048828125;
    let bed=textureSampleLevel(relief,linear_repeat,uv,0.);
    let fade=tile_fade(p);
    let drop=subsidence(p);
    let bed_depth=mix(bed.r*127.5-24.+drop,103.5,fade);
    let depth=bed_depth+water_point.y;
    let shore=bed.b*255.-96.+drop*2.;
    let pixel=dist*2.*length(f.up.xyz)/f.up.w;
    let cosine=max(abs(d.y),abs(d.y+dot(d.xz,state.xy)));
    let footprint=pixel/max(.002,cosine);
    let filter_width=min(footprint,pixel*8.+.04);
    var rain=0.;
    if(f.front.x>0. || (f.front.y>.001 && filter_width<.065)){
        rain=rain_field(p-f.drift);
    }
    let sea=mix(smoothstep(4.,22.,f.storm.y),rain,f.front.x);
    let chop=surface_chop(p,basin,sea,pixel,filter_width,dist);
    let surf=basin.ocean*breaker_share(shore)*smoothstep(-14.,-1.,shore)*(1.-fade);
    let wash=jet_wash(water_point,depth,filter_width);
    let returns=return_waves(p,filter_width,dist);
    var slope=state.xy+chop.tilt+wash.xy+returns.xy;
    var bubbles=vec3f(0.);
    var crest=smoothstep(.18,1.42,water_point.y);
    if(surf>0.){
        let wave=shore_wave(p,shore,bed_depth);
        let normal=shore_normal(uv);
        slope+=normal*wave.tilt*surf*(1.-smoothstep(2.8,14.,footprint));
        bubbles=breaker_foam(p,shore,wave,normal,filter_width)*surf;
        bubbles.z*=.81+.19*bed.a;
        crest+=surf*smoothstep(.06,1.1,wave.height);
    }
    let drops=rainfall(p,basin,filter_width,rain);
    slope+=drops.xy;
    let facet=vec3f(slope.x,1.,slope.y);
    let n=normalize(facet-d*max(0.,dot(facet,d)+.001));
    let r=reflect(d,n);
    let unresolved=smoothstep(.25,13.,footprint);
    let incidence=saturate(dot(-d,n));
    let variance=unresolved*(.006+.014*sea)*(.48+.52*basin.ocean);
    let fresnel=water_fresnel(min(1.,sqrt(incidence*incidence+variance)));
    let roughness=(.12+.65*unresolved+.24*smoothstep(.08,1.4,footprint))*(.54+.72*sea)*(.64+.36*basin.ocean);
    let mirror_width=min(footprint,pixel*2.6+.025);
    let reflected=planar_reflection(d,r,mirror_width,depth,dist,roughness);
    let sunlight=direct_light(water_point);
    let shade=water_shadow(water_point);
    let light=sunlight*shade;
    let shelf=exp(-max(0.,depth)*.116);
    let patches=saturate(1.52*textureSampleLevel(maps,linear_repeat,p*(4./period),22,6.).b-.26);
    let deep=mix(vec3f(.003,.019,.037),vec3f(.005,.057,.084),patches);
    let bay=mix(deep,vec3f(.007,.036,.046),.72*gloom(0.))+shelf*vec3f(.006,.139,.115);
    let inland=mix(vec3f(.004,.021,.026),vec3f(.021,.044,.032),basin.stream)+shelf*vec3f(.019,.055,.038);
    let across=saturate(.45+.55*dot(d,f.key.xyz));
    let translucence=(.69*crest+.24*chop.breaking)*(.24+.76*across*across);
    var body=mix(inland,bay,basin.ocean)*(1.+.28*chop.windrow);
    body+=vec3f(.017,.155,.123)*translucence*(.55+.45*sunlight);
    if(depth<36. && footprint<4.8 && dist<5100.){
        body=transmitted_water(body,water_point,d,n,basin,depth,drop,bed.a,footprint,light);
    }
    let scatter=body*(.35*skylight(0.)+.72*light*f.light.rgb)*(1.-.45*saturate(-reflected.a));
    let evident=smoothstep(-.18,.065,r.y);
    let mirror_light=reflected.rgb*mix(vec3f(1.),vec3f(.65,.78,.88),unresolved);
    var col=mix(scatter,mirror_light,fresnel*(.08+.92*evident));
    col*=1.-.29*(1.-shade)*sunlight;
    col+=local_light(water_point,n)*(.012+.05*body+.5*fresnel);
    if(light>.001 && dot(r,f.key.xyz)>.62){
        let glint=sun_glitter(-d,n,roughness,filter_width,fresnel);
        col+=f.light.rgb*glint*(1.-abs(reflected.a))*light;
    }
    let caps=chop.breaking*basin.ocean*smoothstep(2.,11.,depth)*(.19+.92*sea);
    let source=max(max(bubbles.z,wash.z),max(state.z,caps))+returns.z;
    if(source>.009 || (basin.stream>0. && filter_width<1.4)){
        let offset=bubbles.xy+.31*chop.drift+.32*state.xy;
        let drift=.026*f.scene.water_motion.xy;
        let current=channel_uv(p,basin);
        var mass=source;
        if(basin.stream>0.){
            mass=max(mass,stream_foam(current,basin,depth,filter_width)*(1.-smoothstep(.23,1.4,filter_width)));
        }
        let width=min(filter_width,pixel*2.+.004);
        var fresh=col;
        if(basin.stream>0.){
            fresh=aerated_water(col,current+offset,saturate(mass),width,light,n);
        }
        if(basin.stream<1.){
            col=aerated_water(col,p-drift+offset,saturate(mass),width,light,n);
        }
        col=mix(col,fresh,basin.stream);
    }
    if(rain>0. && filter_width<.065){
        let flicker=length(drops.xy)+.65*dot(drops.xy,f.key.xz);
        col=mix(col,surf_light(light),saturate(.079*flicker+.13*drops.z));
    }
    col+=vec3f(1.,.39,.105)*wash.w*(.06+.24*augmentation());
    if(dist>12000.){col=mix(col,distant_sky(d),smoothstep(12000.,far_air,dist));}
    return col;
}
