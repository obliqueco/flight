struct StormCell {
    bounds:vec4f,
    profile:vec4f,
}

struct Flight {
    vp: mat4x4f, model: mat4x4f,
    eye: vec4f, look: vec4f, right: vec4f, up: vec4f,
    controls: vec4f, devices: vec2f, drift: vec2f,
    engine: vec4f,
    previous_world: mat4x4f, previous_jet: mat4x4f, temporal: vec4f,
    cloud_size: vec2f, reflection_steps: f32, gear: f32,
    impact:vec4f, wreck:vec4f, fragments:array<mat4x4f,13>,
    struts:vec4f, wheels:vec4f, field:vec2f, sweep:vec2f, water:vec4f,
    mirror_size:vec2f, scenery_scale:f32, previous_cloud_width:f32,
    pendant:vec4f, region:vec2f, shot_count:f32, damage:f32,
    rockets:array<mat4x4f,4>, flares:array<vec4f,4>, motors:vec4f,
    fire_groups:vec4f, wind:vec2f,
    fighters:array<mat4x4f,7>, hostile:array<mat4x4f,3>,
    // Hostile fleet at sea, launching ship, shuttle travel, launching fighter.
    catapult:vec4f,
    // Cover, rain, wetness, volume row. Flash, wind, bolt seed, bolt ground.
    sky:vec4f, storm:vec4f, bolt:vec4f, fallen:vec4f, rainfall:vec4f,
    front:vec4f, cells:array<StormCell,3>,
    // The key light is the sun by day and the moon by night. Its color and the
    // ambient color are relative to a low morning sun. `light.w` is night.
    key:vec4f, light:vec4f, ambient:vec4f, solar:vec4f,
    exposure:f32, contrast:f32, saturation:f32, warmth:f32,
    bloom_strength:f32, vignette:f32, grain:f32, focus:f32, blur:f32
}
@group(0) @binding(0) var<uniform> f: Flight;
@group(0) @binding(1) var wave_out: texture_storage_2d<rgba8unorm,write>;
@group(0) @binding(2) var ocean: texture_2d<f32>;
@group(0) @binding(3) var linear_repeat: sampler;

const warm = vec3f(1.0,0.735,0.43);
const mist = vec3f(0.62,0.76,0.9);
fn tile_fade(p:vec2f)->f32 {
    return smoothstep(5250.,7440.,distance(p,f.eye.xz));
}
fn subsidence(p:vec2f)->f32{
    let span=5.*period;
    let q=p+f.region-round((p+f.region)/span)*span;
    let inland=smoothstep(4900.,10500.,length(q));
    if(inland==0.){return 0.;}
    let a=q*(6.2831853/span);
    let bend=sin(a.x*4.+a.y*3.);
    let basin=sin(a.x*9.-a.y*5.+bend*2.)+.72*cos(a.y*13.+a.x*6.-bend)+.38*sin(a.x*23.+a.y*17.);
    return inland*max(0.,115.+155.*basin);
}
fn hash(p:vec2f)->f32 {
    var v = fract(p.xyx * vec3f(.1031,.1030,.0973));
    v += dot(v,v.yzx+33.33);
    return fract((v.x+v.y)*v.z);
}
fn noise(p:vec2f)->f32{
    let i=floor(p);
    let u=smoothstep(vec2f(0),vec2f(1),fract(p));
    return mix(mix(hash(i),hash(i+vec2f(1,0)),u.x),mix(hash(i+vec2f(0,1)),hash(i+1.),u.x),u.y);
}
fn fbm(p:vec2f)->f32{
    return .51*noise(p)+.26*noise(p*2.13)+.14*noise(p*4.4)+.09*noise(p*9.2);
}

@group(0) @binding(37) var habitat:texture_2d<f32>;
fn habitat_at(p:vec2f)->vec4f{
    return textureSampleLevel(habitat,linear_repeat,p/period+.50048828125,0.);
}

struct Biomes{
    base:vec3f,
    weights:vec3f,
    woodland:f32,
    wet:f32,
    warp:f32,
    shore:f32,
}
fn biomes(p:vec3f,n:vec3f)->Biomes{
    let region=habitat_at(p.xz);
    let warp=region.b-.5;
    let streak=noise(vec2f(p.x*.039+p.z*.027,p.y*.078+p.z*.008))-.5;
    let moisture=saturate(region.r+.15*streak);
    let up=n.y+.17*warp+.115*streak;
    let height=p.y+115.*warp+64.*streak;
    var shore=-96.;
    var beach=0.;
    if(p.y<18.){
        let coast=textureSampleLevel(relief,linear_repeat,p.xz/period+.50048828125,0.).ba;
        shore=coast.x*255.-96.;
        let inland=-shore+17.*warp+7.*streak;
        let deposit=coast.y*(1.-smoothstep(43.,79.,inland));
        let pockets=.61*(1.-smoothstep(1.,9.,p.y+3.*streak));
        beach=max(deposit,pockets)*smoothstep(.72,.96,n.y)*(1.-smoothstep(7.,18.,p.y));
    }
    let marsh=smoothstep(.51,.76,moisture)*(1.-smoothstep(10.,56.,p.y))*smoothstep(.77,.96,up);
    let woodland=region.g;
    let alpine=smoothstep(460.,855.,height+110.*(1.-moisture));
    let turf=max(woodland,smoothstep(.51,.82,up)*(1.-alpine)*smoothstep(1.,11.,p.y));
    let snow=smoothstep(790.,1140.,height+90.*n.z+130.*(.5-region.a))*smoothstep(.42,.83,up);
    let damp=1.-smoothstep(10.,23.,-shore+streak*3.);
    let point=p.xz-round((p.xz-f.eye.xz)/period)*period;
    let wet=max(max(max(damp*beach,1.-smoothstep(.15,1.9,p.y)),.57*marsh*(1.-beach)),.6*wetness(point)*(1.-snow));
    let gravel=mix(vec3f(.158,.137,.113),vec3f(.214,.217,.211),alpine*smoothstep(.39,.85,up));
    let stone=mix(gravel*(1.+.45*streak),vec3f(.71,.795,.85),snow);
    let grass=mix(vec3f(.206,.138,.045),vec3f(.064,.147,.034),smoothstep(.22,.66,moisture));
    let meadow=mix(grass,vec3f(.052,.094,.038),marsh);
    let forest=mix(vec3f(.06,.097,.031),vec3f(.024,.061,.026),smoothstep(84.,440.,p.y));
    let lowland=mix(meadow,forest,woodland);
    let sand=mix(vec3f(.71,.524,.294),vec3f(.56,.443,.285),moisture);
    let albedo=mix(mix(stone,lowland,turf),sand,beach);
    let weights=vec3f((1.-turf)*(1.-beach),turf*(1.-beach),beach);
    let tint=(.75+.42*region.a)*(1.+.38*warp+.18*streak)*(1.-.52*wet);
    return Biomes(albedo*tint,weights,woodland,wet,warp,shore);
}

@group(0) @binding(4) var mirror: texture_2d<f32>;
@group(0) @binding(5) var maps: texture_2d_array<f32>;
@group(0) @binding(6) var relief: texture_2d<f32>;
@group(0) @binding(13) var airframe_depth: texture_depth_2d;
@group(0) @binding(14) var shadow_filter: sampler_comparison;
@group(0) @binding(24) var airframe_maps: texture_2d_array<f32>;

fn light_space(p:vec3f)->vec3f {
    let x=normalize(cross(f.key.xyz,vec3f(0,1,0)));
    let y=cross(x,f.key.xyz);
    let q=(p-f.wreck.xyz)*select(1.,.22,f.impact.y>0.);
    return vec3f(dot(q,x)/11.,dot(q,y)/11.,.5-dot(q,f.key.xyz)/24.);
}

fn aircraft_shadow(p:vec3f)->f32 {
    let light=light_space(p-f.model[3].xyz);
    if(max(abs(light.x),abs(light.y))>1. || light.z<0. || light.z>76.){return 1.;}
    let uv=.5+light.xy*vec2f(.5,-.5);
    let size=.55/1024.;
    let z=min(1.,light.z-.0012);
    if(light.z>1.){
        let radius=(light.z-.5)*24.*.00465/22.;
        var light_sum=0.;
        for(var i=0.;i<12.;i+=1.){
            let angle=i*2.399963;
            let offset=vec2f(cos(angle),sin(angle))*sqrt((i+.5)/12.)*radius;
            light_sum+=textureSampleCompareLevel(airframe_depth,shadow_filter,uv+offset,z);
        }
        return mix(light_sum/12.,1.,smoothstep(22.,76.,light.z));
    }
    let a=vec2f(size,size);
    let b=vec2f(size,-size);
    let lit=.25*(textureSampleCompareLevel(airframe_depth,shadow_filter,uv+a,z)
        +textureSampleCompareLevel(airframe_depth,shadow_filter,uv-a,z)
        +textureSampleCompareLevel(airframe_depth,shadow_filter,uv+b,z)
        +textureSampleCompareLevel(airframe_depth,shadow_filter,uv-b,z));
    return lit;
}

// Independent, directionally spread gravity wave spectra. Each channel pair
// stores a surface gradient. Angular frequency follows omega² = g |k|.
@compute @workgroup_size(8,8)
fn waves(@builtin(global_invocation_id) id:vec3u){
    let p=vec2f(id.xy)*(6.283185/256.);
    var swell=vec2f(0);
    var chop=vec2f(0);
    for(var i=0;i<24;i++){
        let a=f32(i)*2.39996;
        let k=round(vec2f(cos(a)*.72,sin(a))*(6.+f32(i)*1.93));
        let l=round(vec2f(sin(a+.73),cos(a+.73)*.64)*(9.+f32(i)*2.8));
        let phase=dot(k,p)-sqrt(61.638*length(k)/839.)*f.eye.w+a*5.7;
        let ripples=dot(l,p)-sqrt(61.638*length(l)/119.)*f.eye.w+a*1.37;
        swell+=normalize(k)*cos(phase)*.054;
        chop+=normalize(l)*cos(ripples)*.056;
    }
    textureStore(wave_out,id.xy,vec4f(.5+swell,.5+chop));
}

struct Ray { @builtin(position) pos:vec4f, @location(0) direction:vec3f }
@vertex fn screen(@builtin(vertex_index) index:u32)->Ray{
    let p=vec2f(f32((index<<1u)&2u),f32(index&2u))*2.-1.;
    return Ray(vec4f(p,1,1),f.look.xyz+f.right.xyz*p.x+f.up.xyz*p.y);
}

fn stratosphere()->f32{
    return smoothstep(3500.,18500.,f.eye.y);
}

fn horizon_sine()->f32{
    let h=max(0.,f.eye.y);
    return sqrt(h*(12742000.+h))/(6371000.+h);
}

fn horizon_light(d:vec3f)->vec3f{
    // The glow spreads and reddens as the sun goes down, then fades.
    let low=1.-smoothstep(.02,.26,f.solar.y);
    let toward=saturate(dot(d.xz,f.solar.xz)/length(f.solar.xz));
    let forward=pow(toward,mix(6.,2.6,low))*smoothstep(-.2,.02,f.solar.y);
    let glow=mix(vec3f(1.26,.84,.48),vec3f(1.12,.40,.15),low);
    let clear=mix(mist,vec3f(.32,.57,.92),stratosphere());
    return mix(clear*skylight(f.eye.y),glow,forward*(1.-.28*stratosphere())*(1.-gloom(f.eye.y)));
}

fn sky(d:vec3f)->vec3f{
    let mu=saturate(dot(d,f.solar.xyz));
    let height=stratosphere();
    let elevation=max(0.,d.y+horizon_sine());
    let column=exp(-max(0.,f.eye.y)/7600.);
    let cosine=dot(d,f.solar.xyz);
    let rayleigh=vec3f(.022,.159,.431)*column*mix(1.,.11,height)*(.83+.35*cosine*cosine)*f.ambient.rgb;
    let horizon=horizon_light(d);
    let depth=exp(-elevation*(7.3+height*48.));
    let limb=vec3f(.035,.24,.68)*height*exp(-elevation*15.)*f.ambient.rgb;
    let dull=gloom(f.eye.y);
    let zenith=mix(rayleigh+limb,vec3f(.36,.425,.48)*skylight(f.eye.y),dull);
    let col=mix(zenith,horizon,depth);
    let aureole=.008*phase(mu,.77)+.00068*phase(mu,.965)+.24*pow(mu,2300.);
    let disk=36.*smoothstep(.999982,.999994,mu);
    let day=smoothstep(-.12,.06,f.solar.y);
    let tint=mix(mix(warm,vec3f(1.1,.42,.12),1.-smoothstep(.02,.26,f.solar.y)),vec3f(1.),.85*height);
    let moon=saturate(dot(d,-f.solar.xyz));
    let moonlight=vec3f(.8,.9,1.)*f.light.w*(.05*pow(moon,900.)+.006*pow(moon,60.));
    return col+(tint*(aureole*column*day+disk)+moonlight)*(1.-dull);
}

// The moon and stars, seen directly. The sea is too rough to mirror them.
// Stars sit in the cells of a grid around the camera, drawn no smaller than a
// pixel so that they do not flicker.
fn stars(d:vec3f)->vec3f{
    if(f.light.w<=.02 || d.y<-.02){return vec3f(0.);}
    let clear=f.light.w*(1.-gloom(f.eye.y));
    let moon=smoothstep(.99990,.99992,dot(d,-f.solar.xyz));
    if(moon>0.){return vec3f(.8,.9,1.)*moon*clear;}
    // Turn the grid away from the compass, so its rows never line up.
    let q=mat3x3f(.36,.48,-.8,-.8,.6,0.,.48,.64,.6)*d*95.;
    let cell=floor(q);
    let seed=lattice(vec3i(cell),1024);
    let bright=pow(hash(seed.xy*917.+seed.z),7.);
    let offset=q-cell-(.17+.66*seed);
    let pixel=95.*2.*length(f.up.xyz)/f.up.w;
    let size=max(.045,.8*pixel);
    let shine=exp(-dot(offset,offset)/(size*size))*(.05+1.5*bright)*step(.45,seed.x);
    let color=mix(vec3f(.72,.84,1.),vec3f(1.,.86,.7),seed.y);
    return color*shine*f.light.w*clear*smoothstep(-.02,.16,d.y);
}

fn high_country(d:vec3f,dist:f32,water:vec3f)->vec3f{
    let p=f.eye.xz+d.xz*dist;
    let ground=textureSampleLevel(relief,linear_repeat,p/period+.50048828125,0.);
    let local=select(24.-127.5*ground.r,max(24.,2040.*ground.g),ground.r<.004)-subsidence(p);
    let q=(p+f.region)*.000022;
    let shelf=fbm(q+vec2f(.76,.43)*noise(q*3.1));
    let height=mix(local,1900.*(shelf-.54),smoothstep(22000.,48000.,dist));
    let coastline=smoothstep(-12.,14.,height);
    let shoal=vec3f(.014,.23,.26)*exp(-abs(height)*.029)*f.ambient.rgb;
    let normal=normalize(vec3f(d.x*dist,6371000.+f.eye.y+d.y*dist,d.z*dist));
    let glint=pow(saturate(dot(reflect(d,normal),f.key.xyz)),115.);
    let ocean_light=water+shoal+vec3f(2.6,1.94,1.15)*f.light.rgb*glint*(.48+noise(q*65.));
    let land=mix(vec3f(.046,.103,.048),vec3f(.27,.23,.135),smoothstep(20.,610.,height));
    let surface=mix(ocean_light,land*(.58+.86*noise(q*21.))*(.4*f.ambient.rgb+.6*f.light.rgb),coastline);
    let nearby=f.front.x*(1.-smoothstep(35000.,51000.,dist));
    if(nearby<=0.){return surface;}
    let light=illumination(moving(vec3f(p.x,0.,p.y)));
    return surface*(1.-.66*nearby*(1.-light.y));
}

fn cloud_banks(d:vec3f,earth:vec3f,incidence:f32)->vec3f{
    let h=f.eye.y-2100.;
    let slope=sqrt(incidence*incidence+2100.*12744100./pow(6371000.+f.eye.y,2.));
    let t=h*(12746200.+f.eye.y)/((6371000.+f.eye.y)*(slope-d.y));
    let fade=smoothstep(39000.,72000.,t)*(1.-smoothstep(180000.,465000.,t))*smoothstep(0.,.026,incidence);
    if(fade<=0.){return earth;}
    let p=(moving(f.eye.xyz).xz+t*d.xz)*.000048;
    let curl=fbm(p*.6);
    let q=p+vec2f(curl,-curl)*1.6;
    let mass=fbm(q)+.18*fbm(q*6.4);
    let coverage=smoothstep(.45,.7,mass+.28*(curl-.5)+.5*f.sky.x);
    let rim=saturate(.56+3.*(mass-fbm(q+f.key.xz*.12)-.09));
    let lit=mix(vec3f(.34,.48,.68)*f.ambient.rgb,vec3f(1.32,1.22,1.04)*f.light.rgb,rim);
    let bank=mix(horizon_light(d),lit,exp(-t*.000008));
    return mix(earth,bank,coverage*fade);
}

fn distant_sky(d:vec3f)->vec3f {
    var col=sky(d);
    let dip=horizon_sine();
    if(d.y < -dip){
        let incidence=sqrt(max(0.,d.y*d.y-dip*dip));
        let dist=(6371000.+f.eye.y)*dip*dip/(-d.y+incidence);
        let haze=exp(-max(0.,dist-15000.)*.000028);
        let reflected=min(sky(vec3f(d.x,-d.y,d.z)),vec3f(1.45,1.32,1.22));
        let water=vec3f(.026,.098,.192)*skylight(f.eye.y)+.037*reflected;
        let air_mass=.105/max(.015,incidence);
        let transmission=exp(-air_mass*vec3f(.52,.91,1.65));
        let scatter=mix(horizon_light(d),vec3f(.14,.36,.68)*f.ambient.rgb,smoothstep(0.,.14,incidence));
        let local=mix(col,water,haze*smoothstep(1550.,3550.,f.eye.y));
        col=local;
        if(f.eye.y>3500.){
            let earth=mix(scatter,high_country(d,dist,water),transmission);
            col=mix(local,cloud_banks(d,earth,incidence),smoothstep(3500.,13500.,f.eye.y));
        }
    }
    return col;
}

struct ScenePixel {
    @location(0) radiance:vec4f,
    @location(1) depth:f32,
}
@fragment fn atmosphere(v:Ray)->ScenePixel{
    return background(v);
}
fn background(v:Ray)->ScenePixel{
    let d=normalize(v.direction);
    let uv=v.pos.xy/vec2f(f.right.w,f.up.w);
    let dist=max(1.,f.eye.y)/max(.000001,-d.y);
    if(d.y>=0. || dist>far_air){return ScenePixel(vec4f(composite(distant_sky(d)+stars(d),uv,far_air),0.),0.);}
    let p=f.eye.xz+dist*d.xz;
    let col=sea_color(d,dist,vec3f(p.x,0.,p.y),vec3f(0));
    return ScenePixel(vec4f(composite(col,uv,dist),0.),dist/length(v.direction));
}
fn sea_color(d:vec3f,dist:f32,water_point:vec3f,state:vec3f)->vec3f{
    let p=water_point.xz;
    let sunlight_here=direct_light(water_point);
    let shade_mask=aircraft_shadow(water_point)*carrier_shadow(water_point);
    let light=sunlight_here*shade_mask;
    let pixel=dist*2.*length(f.up.xyz)/f.up.w;
    let coast_uv=p/period+.50048828125;
    let bed_info=textureSampleLevel(relief,linear_repeat,coast_uv,0.);
    let fade=tile_fade(p);
    let drop=subsidence(p);
    let depth=mix(bed_info.r*127.5-24.+drop,103.5,fade)+water_point.y;
    let offshore=max(0.,bed_info.b*255.-96.+drop*2.);
    let footprint=pixel/sqrt(max(.001,-d.y));
    let broad=(1.-smoothstep(2000.,12000.,dist))*(1.-smoothstep(2.8,26.,footprint));
    let resolved=(1.-smoothstep(590.,4500.,dist))*(1.-smoothstep(.41,4.6,footprint));
    let fine=(1.-smoothstep(125.,1020.,dist))*(1.-smoothstep(.08,.86,footprint));
    var warp=vec2f(0.);
    var w=vec2f(0.);
    var c=vec2f(0.);
    var slope=state.xy+ripples(p,footprint)*.5;
    let sea=mix(smoothstep(6.,22.,f.storm.y),rain_field(p-f.drift),f.front.x);
    if(broad>0.){
        warp=(vec2f(noise(p/86.),noise(p.yx/117.))-.5)*broad;
        w=textureSampleLevel(ocean,linear_repeat,(p+warp*24.)/839.,0.).xy-.5;
        slope+=w*(.136+.12*sea)*broad;
    }
    let q=p+warp*17.+w*3.;
    if(resolved>0.){
        c=textureSampleLevel(ocean,linear_repeat,q/119.,0.).zw-.5;
        slope+=c*(.157+.1*sea)*resolved;
    }
    if(fine>0.){
        let rot=mat2x2f(.798,.603,-.603,.798);
        let micro=transpose(rot)*(textureSampleLevel(ocean,linear_repeat,rot*(q+w*3.)/31.7,0.).zw-.5);
        slope+=micro*.12*fine;
    }
    var foam_cover=0.;
    var crest_light=0.;
    if(offshore<125. && fade<1.){
        let wave=shore_wave(p,offshore);
        let surf=whitewater(p,offshore,wave,footprint);
        let power=wave.energy*bed_info.a*(1.-fade)*smoothstep(0.,12.,offshore);
        let steepness=(.258-.00158*offshore)*(.67*sin(wave.phase)+.32*sin(2.*wave.phase));
        slope+=shore_normal(coast_uv,bed_info.b)*power*steepness*(1.-smoothstep(3.,14.,footprint));
        foam_cover=surf.x*(1.-fade)*mix(.14,1.,bed_info.a);
        crest_light=power*smoothstep(.04,.99,cos(wave.phase));
    }
    let n=normalize(vec3f(slope.x,1.,slope.y));
    let r=reflect(d,n);
    let fresnel=.021+.979*pow(1.-saturate(dot(-d,n)),5.);
    let reflected=planar_reflection(d,r,footprint,depth,dist);
    let jet=saturate(-reflected.a);
    var patches=.5;
    if(broad>0.){
        let uv=(p+warp*90.)/496.;
        patches+=broad*(.68*noise(uv)+.32*noise(uv*2.53)-.5);
    }
    let deep=mix(mix(vec3f(.006,.151,.238),vec3f(.012,.313,.375),patches),vec3f(.055,.15,.185),.75*gloom(0.));
    let shallows=exp(-max(0.,depth)*.033);
    var water=deep+vec3f(.035,.432,.364)*shallows;
    water+=vec3f(.028,.28,.25)*crest_light;
    let horizon=pow(saturate(dot(d,f.key.xyz)),4.);
    let crest=saturate(8.*dot(-slope,f.key.xz))*saturate(1.+d.y);
    water+=vec3f(.018,.154,.129)*crest*(.31+.69*horizon)*sunlight_here;
    if(depth<35. && dist<5100.){
        let floor_mat=material((p+slope*depth)/53.,6,log2(max(1.,pixel*19.3)));
        let ripple=abs(noise(q*.33+f.eye.w*.21)-.5);
        let focus=.24*exp(-ripple*23.)*resolved;
        let bed=sqrt(floor_mat.base)*(floor_mat.arm.r+.22*floor_mat.normal.y+focus);
        let transmission=.83*exp(-.105*max(0.,depth))*(1.-smoothstep(2300.,5100.,dist));
        let bottom=mix(bed*vec3f(.86,1.34,1.43),vec3f(.45,.73,.71),.64*bed_info.a);
        water=mix(water,bottom,transmission);
    }
    let shadow=(1.-shade_mask)*sunlight_here;
    let scatter=water*water*(.23*skylight(0.)+.77*light*f.light.rgb)*(1.-.46*jet);
    var col=mix(scatter,reflected.rgb,fresnel)*(1.-.42*shadow);
    let shine=max(0.,dot(r,f.key.xyz));
    let spread=1./(1.+1.55*min(8.,footprint*footprint));
    col+=headlight(water_point,n)*(.012+.05*water+.5*fresnel);
    col+=warm*f.light.rgb*(.15*pow(shine,68.)+1.3*pow(shine,780.)+8.*spread*pow(shine,5500.*spread))*(1.-abs(reflected.a))*light;
    col=mix(col,surf_light(light),foam_cover);
    if(sea>0. && broad>0. && offshore>40.){
        // Whitecaps ride the steepest crests and drift downwind.
        let q=p+vec2f(3.,-5.)*f.eye.w*.6+w*30.;
        let ridge=1.-abs(2.*noise(q*vec2f(.055,.17))-1.);
        let group=smoothstep(.5,.78,noise(q*.031+7.));
        let froth=smoothstep(.36,.62,fbm(q*vec2f(.7,1.1)+f.eye.w*.4));
        let detail=1.-smoothstep(.8,6.,footprint);
        let caps=sea*group*smoothstep(.84,.98,ridge)*mix(.3,froth,detail)*broad;
        col=mix(col,surf_light(light)*.8,.7*caps);
    }
    if(state.z>.005){
        let foam_uv=p+1.8*(c+w)+state.xy*.65;
        let froth=fbm(foam_uv*1.25+f.eye.w*.55);
        let bubbles=noise(foam_uv*6.7-f.eye.w*1.4);
        let cover=saturate(state.z*(.32+1.1*smoothstep(.32,.73,froth*.72+bubbles*.28)));
        let white=vec3f(.84,1.02,1.12)*(.32*skylight(0.)+.75*light*f.light.rgb)*(.6+.7*froth);
        col=mix(col,white,cover);
    }
    if(dist>12000.){col=mix(col,distant_sky(d),smoothstep(12000.,far_air,dist));}
    return col;
}
// Consecutive layers contain albedo, tangent-space normal and AO/roughness/metalness.
struct Material{base:vec3f,normal:vec3f,arm:vec3f}
fn material(uv:vec2f,layer:i32,lod:f32)->Material{
    let color=textureSampleLevel(maps,linear_repeat,uv,layer,lod).rgb;
    let normal=textureSampleLevel(maps,linear_repeat,uv,layer+1,lod).rgb*2.-1.;
    let arm=textureSampleLevel(maps,linear_repeat,uv,layer+2,lod).rgb;
    return Material(pow(color,vec3f(2.2)),normal,arm);
}
// Gradients keep ground textures sharp at grazing angles.
fn ground(uv:vec2f,layer:i32,dx:vec2f,dy:vec2f)->Material{
    let color=textureSampleGrad(maps,linear_repeat,uv,layer,dx,dy).rgb;
    let normal=textureSampleGrad(maps,linear_repeat,uv,layer+1,dx,dy).rgb*2.-1.;
    let arm=textureSampleGrad(maps,linear_repeat,uv,layer+2,dx,dy).rgb;
    return Material(pow(color,vec3f(2.2)),normal,arm);
}
fn bump_at(uv:vec2f,layer:i32,dx:vec2f,dy:vec2f)->vec2f{
    return textureSampleGrad(maps,linear_repeat,uv,layer+1,dx,dy).xy*2.-1.;
}
fn land_light(color:vec3f,n:vec3f,beam:f32,y:f32)->vec3f{
    let fill=vec3f(.29,.40,.56)*(.42+.58*n.y)*skylight(y);
    return color*(fill+vec3f(2.35,1.8,1.22)*f.light.rgb*saturate(dot(n,f.key.xyz))*beam);
}

fn landscape(p:vec3f,n:vec3f,view:vec3f,dist:f32,beam:f32,px:vec3f,py:vec3f)->vec3f{
    let region=biomes(p,n);
    let distant=land_light(region.base,n,beam,p.y);
    let d=dist/f.scenery_scale;
    if(f.eye.y<0. || d>=3650.){return distant;}
    let footprint=max(length(px),length(py));
    let visibility=(1.-smoothstep(1780.,3650.,d))*(1.-smoothstep(8.,25.,footprint));
    if(visibility<=0.){return distant;}
    let close=(1.-smoothstep(240.,910.,d))*(1.-smoothstep(.73,4.3,footprint));
    let q=p+vec3f(31.,12.,19.)*region.warp;
    var grain=vec3f(1.);
    var arm=vec3f(.95,.85,0.);
    var bump=vec3f(0.);
    if(region.weights.x>.01){
        var weights=max(pow(abs(n),vec3f(4.))-.032,vec3f(0.));
        weights*=region.weights.x/dot(weights,vec3f(1.));
        for(var axis=0;axis<3;axis++){
            let w=weights[axis];
            if(w<.01){continue;}
            var uv=q.xz;
            var dx=px.xz;
            var dy=py.xz;
            if(axis==0){uv=q.zy*vec2f(1.,-1.);dx=px.zy*vec2f(1.,-1.);dy=py.zy*vec2f(1.,-1.);}
            if(axis==2){uv=q.xy*vec2f(1.,-1.);dx=px.xy*vec2f(1.,-1.);dy=py.xy*vec2f(1.,-1.);}
            let rock=ground(uv/122.,0,dx/122.,dy/122.);
            var tilt=rock.normal.xy+.83*bump_at(uv.yx/481.,0,dx.yx/481.,dy.yx/481.).yx;
            var ratio=rock.base*vec3f(4.32,6.94,12.5);
            if(close>0.){
                let fine=ground(uv.yx/14.,0,dx.yx/14.,dy.yx/14.);
                tilt+=.7*close*fine.normal.yx;
                ratio*=mix(1.,clamp(dot(fine.base,vec3f(2.2)),.51,1.6),close*.74);
            }
            grain+=w*(clamp(ratio,vec3f(.32),vec3f(2.3))-1.);
            arm+=w*(rock.arm-vec3f(.95,.85,0.));
            if(axis==0){bump+=w*vec3f(0.,tilt.y,tilt.x);}
            else if(axis==1){bump+=w*vec3f(tilt.x,0.,-tilt.y);}
            else{bump+=w*vec3f(tilt.x,tilt.y,0.);}
        }
    }
    if(region.weights.y>.01){
        let grass=ground(q.xz/97.,3,px.xz/97.,py.xz/97.);
        var tint=clamp(dot(grass.base,vec3f(3.28)),.47,1.61);
        var tilt=grass.normal.xy;
        if(close>0.){
            let rot=mat2x2f(.8,.6,-.6,.8);
            let turf=ground(rot*p.xz/12.,3,rot*px.xz/12.,rot*py.xz/12.);
            tilt+=close*transpose(rot)*turf.normal.xy;
            tint*=mix(1.,clamp(dot(turf.base,vec3f(3.28)),.58,1.54),close*.72);
        }
        if(region.woodland>.01){
            let canopy=noise(p.xz*.187)-.5;
            let amount=region.woodland*(1.-smoothstep(2.,8.,footprint));
            tint*=1.+1.28*amount*canopy;
            tilt+=amount*vec2f(canopy,noise(p.zx*.14)-.5);
        }
        let w=region.weights.y;
        grain+=w*(tint-1.);
        arm+=w*(vec3f(.63+.37*grass.arm.r,grass.arm.gb)-vec3f(.95,.85,0.));
        bump+=w*vec3f(tilt.x,0.,-tilt.y);
    }
    if(region.weights.z>.01){
        let sand=ground(p.xz/53.,6,px.xz/53.,py.xz/53.);
        let w=region.weights.z;
        let ripples=sin(6.5*region.shore+2.6*noise(p.xz*.35))*(1.-smoothstep(.1,.55,footprint));
        grain+=w*(clamp(dot(sand.base,vec3f(6.7)),.52,1.6)-1.)*.52+w*ripples*.047;
        arm+=w*(sand.arm-vec3f(.95,.85,0.));
        bump+=.45*w*vec3f(sand.normal.x,0.,-sand.normal.y);
    }
    let normal=normalize(n+.8*(bump-dot(n,bump)*n));
    let rough=clamp(arm.g*(1.-.58*region.wet),.19,1.);
    let nl=saturate(dot(normal,f.key.xyz))*smoothstep(-.17,.21,dot(n,f.key.xyz));
    let fill=vec3f(.29,.40,.56)*(.42+.58*normal.y)*skylight(p.y)+vec3f(.10,.075,.045)*f.light.rgb*beam*(1.-n.y);
    let color=region.base*grain;
    var lit=color*(fill*arm.r+headlight(p,normal))+beam*sunlight_brdf(color,normal,view,rough,arm.b,nl);
    if(region.shore> -20. && p.y<2.6){
        let wave=shore_wave(p.xz,0.);
        let wash=whitewater(p.xz,region.shore,wave,footprint);
        let glint=pow(1.-saturate(view.y),4.);
        let sheet=mix(lit*vec3f(.55,.91,.97),mist_light(),.13+.48*glint);
        let runup=mix(mix(lit,sheet,wash.y),surf_light(beam),wash.x);
        lit=mix(lit,runup,(1.-smoothstep(1.45,2.6,p.y))*smoothstep(.72,.96,n.y));
    }
    return mix(distant,lit,visibility);
}
fn sunlight_brdf(base:vec3f,normal:vec3f,view:vec3f,rough:f32,metal:f32,nl:f32)->vec3f{
    let half_dir=normalize(view+f.key.xyz);
    let nv=max(.01,dot(normal,view));
    let nh=saturate(dot(normal,half_dir));
    // GGX distribution, Schlick Fresnel and Smith masking.
    let a2=pow(rough,4.);
    let den=nh*nh*(a2-1.)+1.;
    let distribution=a2/(3.14159*den*den);
    let k=(rough+1.)*(rough+1.)*.125;
    let masking=.25/((nl*(1.-k)+k)*(nv*(1.-k)+k));
    let f0=mix(vec3f(.04),base,metal);
    let fresnel=f0+(1.-f0)*pow(1.-saturate(dot(view,half_dir)),5.);
    let diffuse=(1.-fresnel)*(1.-metal)*base;
    let solar=mix(vec3f(2.45,1.87,1.26),vec3f(2.88,2.75,2.56),stratosphere());
    return solar*f.light.rgb*nl*(diffuse+distribution*masking*fresnel*smoothstep(0.,.3,nv));
}
struct Varyings{
    @builtin(position) clip:vec4f,
    @location(0) world:vec3f,
    @location(1) normal:vec3f,
    @location(2) @interpolate(flat) color:vec4f,
    @location(3) local:vec3f,
    @location(4) uv:vec2f,
    @location(5) tangent:vec4f,
    @location(6) @interpolate(flat) params:vec3f
}
fn rotate(v:vec3f, axis:vec3f, angle:f32)->vec3f {
    return v*cos(angle) + cross(axis,v)*sin(angle) + axis*dot(axis,v)*(1.-cos(angle));
}
fn augmentation()->f32{
    return f.engine.y*smoothstep(.5,.96,f.engine.x)*smoothstep(0.,.16,f.engine.w);
}
fn aperture()->f32{
    let dry=smoothstep(.54,.995,f.engine.x);
    return mix(1.-.22*dry,1.06,augmentation());
}
// Blackbody-like emission: red appears first, then green and blue catch up.
fn incandescence(temperature:f32)->vec3f{
    return vec3f(12.,9.,6.5)*exp(vec3f(4.56,8.1,12.3)*(1.-1./max(.05,temperature)));
}
struct Articulated { local:vec3f, normal:vec3f, tangent:vec3f }
// Hostile jets fold the same gear, without simulated wheel spin or struts.
fn undercarriage(p:vec3f,n:vec3f,t:vec3f,id:u32,gear:f32,simulated:f32)->Articulated{
    let nose=id==22u || id==24u;
    let leg=select(select(1u,2u,p.x>0.),0u,nose);
    let hinge=select(vec3f(sign(p.x)*1.062,-.237,1.39),vec3f(0,-.125,-4.81),nose);
    let axle=select(vec3f(0,-2.172,1.53),vec3f(0,-2.284,-4.97),nose);
    let lateral=vec3f(1,0,0);
    let vertical=vec3f(0,1,0);
    var v=Articulated(p,n,t);
    let spin=id>=24u;
    if(spin){
        let a=f.wheels[leg]*simulated;
        v=Articulated(axle+rotate(p-axle,lateral,a),rotate(n,lateral,a),rotate(t,lateral,a));
    }
    let along=hinge.y-p.y;
    let travel=select(clamp((along-1.26)/.375,0.,1.),1.,spin);
    let stroke=f.struts[leg]*simulated;
    v.local.y+=stroke*travel;
    if(!spin){
        let knee=1.-smoothstep(.04,.18,abs(along-1.421));
        v.local.z+=select(1.,-1.,nose)*knee*stroke*.45;
    }
    if(nose){
        let steer=-f.struts.w*travel*simulated;
        v=Articulated(hinge+rotate(v.local-hinge,vertical,steer),
            rotate(v.normal,vertical,steer),rotate(v.tangent,vertical,steer));
    }
    let fold=select(1.,-1.,nose)*radians(90.)*(1.-smoothstep(1./6.,1.,gear));
    return Articulated(hinge+rotate(v.local-hinge,lateral,fold),
        rotate(v.normal,lateral,fold),rotate(v.tangent,lateral,fold));
}
fn gear_door(p:vec3f,n:vec3f,t:vec3f,id:u32,gear:f32)->Articulated{
    let side=sign(p.x);
    let axis=vec3f(0,0,1);
    var hinge=vec3f(side*.826,-.933,0);
    var angle=radians(-93.);
    if(id==19u){
        hinge=vec3f(side*.389,-.685,0);
        angle=radians(101.);
    }else if(id==20u){
        hinge=vec3f(side*1.603,-.912,0);
        angle=radians(97.);
    }
    angle*=side*smoothstep(0.,1./6.,gear);
    return Articulated(hinge+rotate(p-hinge,axis,angle),rotate(n,axis,angle),rotate(t,axis,angle));
}
fn aircraft(p:vec3f,n:vec3f,t:vec3f,id:u32,finish:u32)->Articulated{
        if(finish>=14u){return tailhook(p,n,finish);}
        if(id>=22u){return undercarriage(p,n,t,id,f.gear,1.);}
        if(id>=19u){return gear_door(p,n,t,id,f.gear);}
        if(id==18u){
            let center=vec2f(sign(p.x)*1.04,0.);
            let radial=p.xy-center;
            let u=saturate((p.z-6.17)/.8);
            let open=aperture()-1.;
            let scale=1.+open*smoothstep(0.,1.,u);
            let slope=radial*open*7.5*u*(1.-u);
            let normal=vec3f(n.xy,scale*n.z-dot(n.xy,slope));
            return Articulated(vec3f(center+radial*scale,p.z),normal,vec3f(t.xy*scale+slope*t.z,t.z));
        }
        // Local axes are right, up, aft. Rotate each rigid mesh and its
        // normals about the hinge using the actuator's actual deflection.
        let side=sign(p.x);
        var hinge=vec3f(0,.08,3.);
        var axis=vec3f(1,0,0);
        var angle=0.;
        switch id {
            case 11u: { angle=f.controls.x; }
            case 12u: { angle=select(-side*f.controls.y, .24, wing_stage(side>0.)>=3u); }
            case 13u: { hinge=vec3f(0,-.04,5.8); angle=f.controls.z; }
            case 14u: {
                hinge=vec3f(side*1.39,0,5.48);
                axis=normalize(vec3f(side*.38,1,0));
                angle=-f.controls.w;
            }
            case 15u: { hinge=vec3f(0,.202,3.793); angle=-f.devices.x; }
            case 16u: { hinge=vec3f(0,-.121,3.793); angle=f.devices.x; }
            case 17u: {
                hinge=vec3f(side*2.2,.128,-1.51);
                axis=normalize(vec3f(3.8,-side*.0456,side*3.65));
                angle=-f.devices.y;
            }
            default: {}
        }
        let local=hinge+rotate(p-hinge,axis,angle);
        return Articulated(local,rotate(n,axis,angle),rotate(t,axis,angle));
}
// Alpha marks hostile ships. Opaque geometry never blends with it.
const hostile_hull=.75;
fn wing_stage(right:bool)->u32 {
    return (u32(f.damage)>>select(0u,8u,right))&255u;
}
fn component(id:u32)->mat4x4f {
    if((id==1u || id==2u) && wing_stage(id==2u)==4u){
        if(f.impact.y>0.){return mat4x4f();}
        return f.fragments[id];
    }
    if(f.impact.y>0.){return f.fragments[id];}
    return mat4x4f(vec4f(1,0,0,0),vec4f(0,1,0,0),vec4f(0,0,1,0),vec4f(0,0,0,1));
}
@vertex fn cast_shadow(@location(0) p:vec3f,@location(5) params:vec4u,@builtin(instance_index) id:u32)->@builtin(position) vec4f{
    let v=aircraft(p,vec3f(0),vec3f(0),id,params.x);
    let offset=component(params.w)*vec4f(v.local,1);
    return vec4f(light_space((f.model*vec4f(offset.xyz,0)).xyz),1.);
}
@vertex fn geometry(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) c:vec4f,
                    @location(3) uv:vec2f,@location(4) t:vec4f,@location(5) params:vec4u,
                    @builtin(instance_index) instance:u32)->Varyings{
    let id=instance&31u;
    if(id>=28u){
        var model=f.rockets[id-28u];
        if(instance>=60u){model=f.hostile[id-28u];}
        let world=model*vec4f(p,1);
        let basis=mat3x3f(model[0].xyz,model[1].xyz,model[2].xyz);
        return Varyings(f.vp*world,world.xyz,basis*n,c,p,uv,vec4f(basis*t.xyz,t.w),vec3f(-1.,vec2f(params.yz)/255.));
    }
    if(id>=26u){
        let index=instance>>5u;
        let origin=carrier_origin(index);
        let flag=vec4f(c.rgb,select(1.,hostile_hull,index>=2u));
        if(params.x==13u){
            return rope_vertex(p,n,uv,params.w,origin);
        }
        let point=origin+deck_motion(p,params.w,origin,index);
        return Varyings(f.vp*vec4f(point,1),point,n,flag,p,uv,t,vec3f(f32(params.x),1.,1.));
    }
    if(id>=10u){
        if(instance>=32u){
            var model=f.fighters[(instance>>5u)-1u];
            let gear=model[0].w;
            model[0].w=0.;
            var v=Articulated(p,n,t.xyz);
            if(id>=22u){v=undercarriage(p,n,t.xyz,id,gear,0.);}
            else if(id>=19u){v=gear_door(p,n,t.xyz,id,gear);}
            let point=model*vec4f(v.local,1);
            let basis=mat3x3f(model[0].xyz,model[1].xyz,model[2].xyz);
            let stripe=p.y>2.1 || (abs(p.x)>4.9 && abs(p.x)<5.8);
            let paint=select(c.rgb*vec3f(.72,.77,.82),vec3f(.74,.076,.028),stripe);
            return Varyings(f.vp*point,point.xyz,basis*v.normal,vec4f(paint,c.a),v.local,uv,
                            vec4f(basis*v.tangent,t.w),vec3f(-2.-select(f32(params.x),0.,params.x>=14u),vec2f(params.yz)/255.));
        }
        let v=aircraft(p,n,t.xyz,id,params.x);
        let model=f.model*component(params.w);
        let point=model*vec4f(v.local,1);
        let basis=mat3x3f(model[0].xyz,model[1].xyz,model[2].xyz);
        return Varyings(f.vp*point,point.xyz,basis*v.normal,c,select(v.local,p,params.x==2u),uv,
                        vec4f(basis*v.tangent,t.w),vec3f(select(f32(params.x),0.,params.x>=14u),vec2f(params.yz)/255.));
    }
    let offset=(vec2f(f32((id-1u)%3u),f32((id-1u)/3u))-1.)*period;
    var local=p;
    var normal=n;
    let level=(instance>>5u)&7u;
    if(params.z==level+1u){
        let blend=f32(instance>>8u)/65535.;
        let height=f32(params.x+256u*params.y)/16.-128.;
        let slope=(uv*65535.-32768.)/32.;
        local.y=mix(p.y,height,blend);
        normal=mix(n,vec3f(slope.x,n.y,slope.y),blend);
    }
    local.y-=subsidence(local.xz+offset);
    let point=local+vec3f(offset.x,0.,offset.y);
    return Varyings(f.vp*vec4f(point,1),point,normal,c,local,uv,t,vec3f(0));
}
fn micro_surface(layer:i32,uv:vec2f,dx:vec2f,dy:vec2f)->vec3f{
    let span=max(dot(dx,dx),dot(dy,dy));
    if(span>=.0025){return vec3f(0.);}
    let packed=textureSampleGrad(maps,linear_repeat,uv,layer,dx,dy).rgb;
    return (packed*2.-1.)*(1.-smoothstep(.0001,.0025,span));
}

fn shade(v:Varyings,dist:f32)->vec3f{
    let view=normalize(f.eye.xyz-v.world);
    var n=normalize(v.normal);
    var col:vec3f;
    let h=v.world.y;
    let p=v.local;
    let footprint=max(.0001,length(fwidth(p)));
    let variation=dot(dpdx(n),dpdx(n))+dot(dpdy(n),dpdy(n));
    let px=dpdx(p);
    let py=dpdy(p);
    let dx=dpdx(v.uv);
    let dy=dpdy(v.uv);
    if(v.color.a>0.){
        let bandit=v.params.x<=-2.;
        let finish=select(v.params.x,-v.params.x-2.,bandit);
        let is_ship=finish>=10.;
        if(!bandit && finish==0. && abs(v.color.a-.502)<.001 && f.impact.y==0. && wing_stage(p.x>0.)>=3u){
            let holes=f.fragments[0][0];
            let cut=select(holes.x,holes.z,p.x>0.);
            if(abs(abs(p.x)-cut)<.12){discard;}
        }
        // Only the painted skin tears. Leave the separate metalwork visible.
        if(!bandit && finish==2. && f.impact.y==0. && abs(p.x)>2.3 && p.z<3.1){
            let stage=wing_stage(p.x>0.);
            if(stage>0u){
                let holes=f.fragments[0][0];
                let delta=vec2f(abs(p.x),p.z)-select(holes.xy,holes.zw,p.x>0.);
                let radius=.17+.31*f32(min(stage,3u)-1u);
                let edge=length(delta*vec2f(.84,1.))+.045*sin(p.x*51.)+.035*sin(p.z*39.);
                if(edge<radius){discard;}
            }
        }
        if((is_ship || f.impact.y>0.) && h<0.){
            let cell=v.world.xz-f.water.xy;
            if(f.eye.y<0. || f.water.z==0. || any(cell<vec2f(0)) || any(cell>vec2f(f.water.w))){discard;}
        }
        if(dot(n,view)<0.){n=-n;}
        let beam=direct_light(v.world)*aircraft_shadow(v.world+.024*n)*carrier_shadow(v.world+.08*n);
        let q=vec2f(abs(p.x)-1.04,p.y);
        var arm=vec3f(1.,v.params.yz);
        var paint=v.color.rgb;
        if(finish==13.){
            let phase=6.283185*(6.*v.uv.y-21.*p.x);
            let detail=1.-smoothstep(.006,.029,abs(px.x)+abs(py.x)+.28*(abs(dx.y)+abs(dy.y)));
            let groove=detail*cos(phase);
            paint=vec3f(.255,.268,.28)*(1.+.32*groove);
            arm=vec3f(.95,.39-.08*groove,.81);
            n=normalize(n+.24*detail*sin(phase)*cross(v.tangent.xyz,n));
        }else if(finish==2. || is_ship){
            var surface_maps:Material;
            switch i32(finish){
                case 10: {surface_maps=deck_surface(v.uv,dx,dy);}
                case 11: {surface_maps=paint_maps(hull_maps,v.uv,dx,dy);}
                case 12: {surface_maps=paint_maps(fitting_maps,v.uv,dx,dy);}
                default: {surface_maps=paint_maps(airframe_maps,v.uv,dx,dy);}
            }
            paint*=surface_maps.base;
            if(is_ship && v.color.a<.9){paint=hostile_livery(paint,p,finish);}
            let t=normalize(v.tangent.xyz-n*dot(v.tangent.xyz,n));
            n=normalize(mat3x3f(t,cross(n,t)*v.tangent.w,n)*surface_maps.normal);
            arm*=surface_maps.arm;
            if(finish==10. && n.y>.65){
                let grit=micro_surface(14,p.xz*.5,px.xz*.5,py.xz*.5);
                let flecks=micro_surface(14,p.zx*1.85,px.zx*1.85,py.zx*1.85);
                let coat=grit+.48*flecks.yxz;
                n=normalize(n+vec3f(coat.x,0.,coat.y)*.75);
                paint*=1.+.44*coat.z;
                arm.g=clamp(arm.g+.15*coat.z,.18,1.);
            }else{
                let repeats=select(8.,32.,finish==11.);
                let coat=micro_surface(13,v.uv*repeats,dx*repeats,dy*repeats);
                n=normalize(n+t*coat.x+cross(n,t)*v.tangent.w*coat.y);
                paint*=1.-.095*coat.z;
                arm.g=clamp(arm.g+.21*coat.z,.12,1.);
            }
        }
        let water=select(f.rainfall.w,wetness(v.world.xz),is_ship || bandit);
        let player_skin=!is_ship && !bandit && (finish==1. || finish==2.) && f.impact.y==0.;
        var soaked=select(0.,water*smoothstep(-.55,.3,n.y),finish<=2. || is_ship);
        if(player_skin){soaked=water*(.24+.76*smoothstep(-.55,.3,n.y));}
        var pool=.6;
        var runoff=0.;
        var rim=0.;
        if(soaked>0.){
            let smooth_normal=faceForward(normalize(v.normal),-view,normalize(v.normal));
            var tilt=vec3f(0.);
            if(finish==10.){
                let at=v.world.xz+f.region;
                pool=smoothstep(.95-.55*water,1.12-.55*water,.72*noise(at*.12)+.42*noise(at*.57));
                let rippled=ripples(v.world.xz,footprint);
                tilt=vec3f(rippled.x,0.,rippled.y);
            }else if(player_skin){
                let pixel=min(length(px),length(py));
                let basis=mat3x3f(f.model[0].xyz,f.model[1].xyz,f.model[2].xyz);
                let local_n=transpose(basis)*smooth_normal;
                let drops=airframe_water(p,local_n,pixel);
                let gradient=basis*drops.xyz;
                tilt=gradient-smooth_normal*dot(gradient,smooth_normal);
                runoff=drops.w;
                rim=saturate(.25*length(tilt)+dot(tilt,vec3f(0.,.72,0.)+.55*f.key.xyz)-.3*dot(tilt,view));
                let shear=smoothstep(15.,135.,water_tracks[0].w);
                let sheet=vec2f(p.x+.4*p.y,p.z);
                let run=mix(noise(sheet*9.),noise(sheet*vec2f(42.,1.6)),shear);
                pool=saturate(.16+.58*run+.65*runoff);
            }
            paint*=1.-soaked*(.29*(1.-arm.b)+.34*runoff);
            n=normalize(mix(n,smooth_normal,soaked*(.3+.65*pool))+soaked*tilt);
            arm.g=mix(arm.g,mix(.36,.08,pool),soaked);
        }
        let r=reflect(-view,n);
        let roughness=clamp(sqrt(arm.g*arm.g+min(.16,.62*variation)),.105,1.);
        var environment=environment_light(r,roughness);
        if(finish==10. && soaked>0.){environment=mix(environment,jet_mirror(v.world,r,environment),soaked);}
        let edge=pow(1.-saturate(dot(n,view)),5.);
        let nl=saturate(dot(n,f.key.xyz));
        let spec=saturate(dot(n,normalize(f.key.xyz+view)));
        let fill=mix(vec3f(.072,.125,.16),vec3f(.31,.443,.62)*(1.-.89*stratosphere()),.5+.5*n.y)*skylight(h);
        let f0=mix(vec3f(.04),paint,arm.b);
        let fresnel=mix(f0,max(f0,vec3f(1.-roughness)),edge);
        col=arm.r*(paint*(1.-arm.b)*fill+fresnel*environment);
        col+=beam*sunlight_brdf(paint,n,view,roughness,arm.b,nl);
        if(finish==10.){
            col*=deck_occlusion(v.world);
            col+=deck_lights(v.world,n,paint,footprint);
            // Standing water adds a clear coat over the rough deck.
            col=mix(col,environment,soaked*(.25+.6*pool)*(.02+.98*edge));
        }
        if(is_ship || bandit){col+=paint*headlight(v.world,n);}
        else{col+=paint*cabin_light(p);}
        if(is_ship){
            // Floodlights on the island keep the ship visible at night.
            col+=paint*vec3f(1.,.78,.52)*(.035+.13*saturate(n.y))*f.light.w;
        }
        if(finish==1.){
            let polish=1./(1.+min(8.,55.*variation));
            let glass=.142+.78*pow(1.-saturate(dot(n,view)),3.);
            col=mix(vec3f(.008,.022,.035),environment*vec3f(.74,.94,1.),glass);
            if(!bandit){col+=cabin_light(p)*(.35+.65*saturate(1.-dot(n,view)));}
            col+=warm*f.light.rgb*beam*(6.*polish*pow(spec,900.*polish)+.21*pow(spec,26.));
        }
        if(runoff>0.){
            let coat=.02+.98*edge;
            let reflection=mix(environment,skylight(h)*vec3f(.58,.69,.84),.7);
            let highlight=coat+(1.-coat)*(.104+.66*rim);
            col=mix(col*(1.-.32*runoff*soaked),reflection,soaked*runoff*highlight);
        }
        if(finish==5.){
            let nav=select(vec3f(1.,.008,.002),vec3f(.003,1.,.036),p.x>0.);
            let flash=1.-smoothstep(.018,.056,abs(fract(f.eye.w*.94)-.5));
            col=nav*22.+vec3f(40.)*flash;
        }
        if(finish==6.){col=vec3f(.004,.007,.01);}
        if(finish==7.){
            let pulse=1.-smoothstep(.016,.095,abs(fract(f.eye.w*1.2)-.9));
            col=paint*(2.+20.*pulse);
        }
        let burn=select(augmentation(),.28,bandit);
        if(!is_ship && !bandit && p.z>4.5){
            let source=vec3f(sign(p.x)*1.04,0.,7.82);
            let delta=source-p;
            let facing=dot(n,normalize((f.model*vec4f(delta,0)).xyz));
            col+=vec3f(1.,.26,.068)*burn*(.29+saturate(facing))*1.3/(.35+dot(delta,delta));
        }
        if(finish==3.){
            let r=length(q);
            let vane=cos(21.*atan2(q.x,q.y))*smoothstep(3.,9.,r/footprint);
            let ring=exp(-1700.*pow(abs(r-.45),2.))+.55*exp(-1300.*pow(abs(r-.262),2.));
            let liner=.37+.13*vane+.12*cos(76.*r);
            let metal=incandescence(f.look.w)*(liner+1.6*ring);
            let flame=vec3f(1.,.44,.105)*burn*2.2*(liner+1.16*ring);
            let core=metal+flame;
            col=vec3f(.012,.015,.021)+core*(1.-smoothstep(.55,.7,r));
        }
        if(finish==4.){
            let rib=.5+.5*cos(48.*atan2(q.x,q.y))*(1.-smoothstep(.035,.105,footprint));
            let ring=.68+.2*rib+.12*cos(59.*p.z);
            let exit=smoothstep(6.1,7.,p.z);
            col=ring*(vec3f(.034,.039,.053)*exit+incandescence(f.look.w*mix(.94,.78,exit))
                +vec3f(1.,.219,.041)*burn*(.7-.3*exit));
        }
        if(finish==8.){col+=.7*incandescence(f.look.w*.97);}
        if(finish==9.){col+=incandescence(f.look.w*mix(.4,.62,smoothstep(6.3,6.97,p.z)));}
        if(!is_ship && !bandit && finish>=0. && f.impact.y>0.){
            if(finish==5. || finish==7.){col=vec3f(.01);}
            col*=1.-.82*smoothstep(0.,.6,f.impact.x)*f.impact.w*(1.-.65*f.impact.z);
        }
    }else{
        if(h<0. || tile_fade(v.world.xz)>=1.){discard;}
        let ground_light=direct_light(v.world)*aircraft_shadow(v.world);
        let field=v.world.xz+f.region-vec2f(f.field.x,0.);
        let edge=max(abs(field.x)-208.,abs(field.y)-f.field.y-84.);
        var paved=0.;
        if(edge<=0.){
            let field_color=airfield(field,view,ground_light,px,py);
            col=field_color.rgb;
            paved=field_color.a;
        }else{
            col=landscape(p,n,view,dist,ground_light,px,py);
            if(edge<46.){
                let verge=smoothstep(0.,22.+24.*noise(field*.026),edge);
                col=mix(airfield(field,view,ground_light,px,py).rgb,col,verge);
            }
        }
        if(f.sky.z>0. && f.eye.y>=0. && dist<2500.){
            let wet=wet_ground(col,v.world,n,view,footprint,paved);
            col=mix(wet,col,smoothstep(1500.,2500.,dist));
        }
        col=mix(col,mist_light(),smoothstep(4900.,7700.,distance(f.eye.xz,v.world.xz))*.44);
    }
    if(f.impact.y>0. && f.impact.z==0.){
        col=impact_light(col,v.world-f.model[3].xyz,n);
    }
    for(var i=0u;i<u32(f.shot_count);i++){
        let source=f.flares[i];
        let t=source.w;
        let delta=source.xyz-v.world;
        let d2=dot(delta,delta);
        if(d2>10000.){continue;}
        if(t<0.){
            let light=saturate(-t-.01)*(.14+saturate(dot(n,normalize(delta))));
            col+=vec3f(1.,.32,.076)*light*2.2/(.5+d2);
        }else{
            let grain=noise(delta.xz*.27)+.46*noise(delta.xz*1.3);
            let char=(1.-smoothstep(32.,350.,d2*(.4+grain)))*smoothstep(.04,.42,t);
            let flicker=.89+.12*sin(21.*t)+.07*sin(35.*t+2.)+.21*(grain-.7);
            let flash=16.*exp(-10.*t)+2.6*exp(-2.8*t)+(1.-smoothstep(7.,11.,t))*flicker;
            let facing=saturate(dot(n,normalize(delta+vec3f(0,7,0))));
            col=col*(1.-char*.93)+vec3f(1.,.18,.021)*flash*(.12+facing)*85./(65.+d2);
        }
    }
    return col;
}
@fragment fn reflection(v:Varyings)->@location(0) vec4f{
    let dist=distance(v.world,f.eye.xyz);
    let behind=dist*v.world.y/max(.1,v.world.y-f.eye.y);
    let fog=1.-exp(-behind*.000113);
    let color=vec4f(mix(shade(v,dist),mist_light(),fog),select(1.,-1.,v.color.a>0. && v.params.x<10.));
    let fade=tile_fade(v.world.xz);
    if(fade>0.){return mix(color,mirror_background(v.clip.xy),fade);}
    return color;
}
@fragment fn surface(v:Varyings)->ScenePixel{
    let dist=distance(v.world,f.eye.xyz);
    let rgb=composite(shade(v,dist),v.clip.xy/vec2f(f.right.w,f.up.w),dist);
    var color=vec4f(rgb,0.);
    let fade=tile_fade(v.world.xz);
    if(fade>0.){
        let behind=background(Ray(v.clip,v.world-f.eye.xyz));
        color=mix(color,behind.radiance,fade);
    }
    return ScenePixel(color,select(1.,-1.,v.color.a>0. && v.params.x>=0. && v.params.x<10.)/v.clip.w);
}
