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
    flow:vec4f, shear:vec4f, advection:vec4f,
    // The key light is the sun by day and the moon by night. Its color and the
    // ambient color are relative to a low morning sun. `light.w` is night.
    key:vec4f, light:vec4f, ambient:vec4f, solar:vec4f,
    climb:array<vec4f,5>, sky_contrast:vec4f, sky_rise:vec4f, dome:array<vec4f,192>,
    exposure:f32, contrast:f32, saturation:f32, warmth:f32,
    bloom_strength:f32, vignette:f32, grain:f32, focus:f32, blur:f32, epic:f32,
    cloud_stride:f32, detail_layers:f32,
    ship_x:vec3f, mirror_shift_x:f32, ship_y:vec3f, mirror_shift_y:f32, ship_depth:vec4f,
    scar:vec4f, skid:array<vec4f,32>,
    swell:array<vec4f,32>,
}
@group(0) @binding(0) var<uniform> f: Flight;
@group(0) @binding(1) var wave_out: texture_storage_2d<rgba16float,write>;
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
@group(0) @binding(43) var canopy_height:texture_2d<f32>;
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
    snow:f32,
}
fn biomes(p:vec3f,n:vec3f,region:vec4f)->Biomes{
    let warp=region.b-.5;
    let fault=p.xz+vec2f(.37,-.28)*p.y+vec2f(59.,-33.)*warp;
    let veins=noise(fault*vec2f(.024,.037))-.5;
    let streak=.66*veins+.34*(noise(fault.yx*.117+veins)-.5);
    let moisture=saturate(region.r+.15*streak);
    let up=n.y+.17*warp+.115*streak;
    let height=p.y+115.*warp+64.*streak;
    var shore=-96.;
    var beach=0.;
    if(p.y<18.){
        let coast=textureSampleLevel(relief,linear_repeat,p.xz/period+.50048828125,0.).ba;
        shore=coast.x*255.-96.;
        let inland=-shore+17.*warp+7.*streak;
        let pocket=smoothstep(.936,.995,n.y)*(1.-smoothstep(8.,31.,inland));
        let deposit=max(coast.y,pocket)*(1.-smoothstep(22.,58.,inland));
        let outcrop=smoothstep(.45,.81,region.a+.85*streak+.45*warp);
        beach=deposit*(1.-.91*outcrop)*smoothstep(.86,.985,n.y)*(1.-smoothstep(5.,14.,p.y));
    }
    let marsh=smoothstep(.51,.76,moisture)*(1.-smoothstep(10.,56.,p.y))*smoothstep(.77,.96,up);
    let woodland=region.g;
    let alpine=smoothstep(380.,730.,height+110.*(1.-moisture)+85.*(region.a-.5));
    let turf=max(woodland,smoothstep(.62,.89,up)*(1.-alpine)*smoothstep(1.,11.,p.y))*smoothstep(1.,32.,-shore+9.*streak);
    let drift=height+95.*n.z+160.*(.5-region.a)+199.*streak;
    let snow=smoothstep(745.,865.,drift)*smoothstep(.52,.72,up+.27*streak+.11*smoothstep(990.,1250.,height));
    let damp=(1.-smoothstep(6.,19.,-shore+streak*3.))*(1.-smoothstep(.8,2.7,p.y));
    let point=p.xz-round((p.xz-f.eye.xz)/period)*period;
    let wet=max(max(max(damp*beach,1.-smoothstep(.15,1.9,p.y)),.57*marsh*(1.-beach)),.6*wetness(point)*(1.-snow));
    let gravel=mix(vec3f(.104,.106,.113),vec3f(.246,.215,.179),smoothstep(.46,.94,up)*(.55+.45*moisture));
    let stone=mix(gravel*(1.+.89*streak),vec3f(.83,.91,.98),snow);
    let grass=mix(vec3f(.247,.164,.065),vec3f(.095,.152,.052),smoothstep(.24,.71,moisture));
    var meadow=mix(grass,vec3f(.052,.094,.038),marsh);
    if(p.y<120. && turf>.01){
        let basin=mat2x2f(.8,.6,-.6,.8)*p.xz;
        let channel=basin+vec2f(52.,-38.)*warp+vec2f(12.,19.)*veins;
        let flow=noise(channel*vec2f(.006,.012));
        let depth=abs(flow-.48+.045*streak);
        let bank=(1.-smoothstep(.009,.049,depth))*smoothstep(.18,.61,moisture+.25*warp);
        let field=noise(channel.yx*vec2f(.014,.004)+flow);
        let dry=smoothstep(.48,.87,field+.42*streak+.25*(.54-moisture));
        let earth=smoothstep(.82,1.08,field+.52*veins+.32*streak);
        var cover=mix(meadow,vec3f(.203,.174,.084),.55*dry);
        cover=mix(cover,vec3f(.121,.092,.063),earth*.82);
        cover=mix(cover,vec3f(.037,.066,.033),bank*.8);
        meadow=mix(meadow,cover,1.-smoothstep(36.,120.,p.y));
    }
    let forest=mix(vec3f(.089,.122,.042),vec3f(.037,.072,.037),smoothstep(84.,440.,p.y));
    let lowland=mix(meadow,forest,woodland);
    let sand=mix(vec3f(.71,.524,.294),vec3f(.56,.443,.285),moisture);
    let albedo=mix(mix(stone,lowland,turf),sand,beach);
    let weights=vec3f((1.-turf)*(1.-beach),turf*(1.-beach),beach);
    let tint=(.75+.42*region.a)*(1.+.38*warp+.18*streak)*(1.-.52*wet);
    return Biomes(albedo*mix(tint,1.,snow*.87),weights,woodland,wet,warp,shore,snow);
}

@group(0) @binding(4) var mirror: texture_2d<f32>;
@group(0) @binding(5) var maps: texture_2d_array<f32>;
@group(0) @binding(6) var relief: texture_2d<f32>;
@group(0) @binding(13) var airframe_depth: texture_depth_2d;
@group(0) @binding(14) var shadow_filter: sampler_comparison;
@group(0) @binding(24) var detail_maps: texture_2d_array<f32>;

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
    textureStore(wave_out,id.xy,vec4f(swell,chop));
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

fn sun_at(y:f32)->vec3f{
    let part=saturate((vec4f(y)-vec4f(0.,500.,1500.,3000.))*vec4f(f.climb[0].w,f.climb[1].w,f.climb[2].w,f.climb[3].w));
    return f.light.rgb+part.x*f.climb[0].rgb+part.y*f.climb[1].rgb+part.z*f.climb[2].rgb
        +part.w*f.climb[3].rgb+saturate((y-6000.)*f.climb[4].w)*f.climb[4].rgb;
}

fn sky_fill(n:vec3f,y:f32)->vec3f{
    let facing=dot(n.xz,normalize(f.solar.xz));
    return skylight(y)*(1.+f.sky_contrast.rgb*facing*(1.-gloom(y)));
}

fn sky_radiance(up:f32,mu:f32)->vec3f{
    let uv=vec2f(11.*pow(saturate(.5-.5*mu),1./3.),15.*sqrt(saturate(up)));
    let cell=min(vec2u(uv),vec2u(10,14));
    let t=uv-vec2f(cell);
    let i=cell.x+12u*cell.y;
    let a=mix(f.dome[i].rgb,f.dome[i+1u].rgb,t.x);
    let b=mix(f.dome[i+12u].rgb,f.dome[i+13u].rgb,t.x);
    let day=smoothstep(-.14,-.04,f.solar.y);
    let night=mix(mist,vec3f(.022,.159,.431),smoothstep(0.,.55,up))*f.ambient.rgb;
    let air=exp(-max(0.,abs(f.eye.y)-12000.)*.00013*smoothstep(0.,.18,up));
    return mix(night,mix(a,b,t.y),day)*air;
}

fn horizon_light(d:vec3f)->vec3f{
    return mix(sky_radiance(0.,dot(d,f.solar.xyz)),mist_light(),gloom(f.eye.y));
}

fn sky(d:vec3f)->vec3f{
    let dip=horizon_sine();
    let up=saturate((d.y+dip)/(1.+dip));
    let mu=dot(d,f.solar.xyz);
    let clear=sky_radiance(up,mu);
    let moon=saturate(-mu);
    let moonlight=vec3f(.8,.9,1.)*f.light.w*(.05*pow(moon,900.)+.006*pow(moon,60.));
    let overcast=mix(mist,vec3f(.36,.425,.48),up)*skylight(f.eye.y);
    return mix(clear+moonlight,overcast,gloom(f.eye.y));
}

fn solar_beam()->vec3f{
    return sun_at(f.eye.y)*vec3f(.875,.668,.5)*smoothstep(-.068,-.06,f.solar.y);
}

fn solar_disc(d:vec3f)->vec3f{
    let disc=1.-smoothstep(.003974,.005376,length(d-f.solar.xyz));
    return 60.*solar_beam()*disc*(1.-gloom(f.eye.y));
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
    let q=(p+f.region)*.000022;
    let reach=length(d.xz)*dist;
    var height=-120.;
    if(reach>24000.){
        let shelf=fbm(q+vec2f(.76,.43)*noise(q*3.1));
        height=mix(height,1900.*(shelf-.54),smoothstep(24000.,42000.,reach));
    }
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
    let lit=mix(vec3f(.34,.48,.68)*f.ambient.rgb,vec3f(1.32,1.22,1.04)*sun_at(2100.),rim);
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
        let local=mix(col,water,haze*smoothstep(.008,.135,incidence));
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
struct Mountain {
    @builtin(position) clip:vec4f,
    @location(0) world:vec3f,
}
fn ridge_height(p:vec2f)->f32{
    let cell=(vec2i(p/16.)+512)&vec2i(1023);
    let land=dot(textureLoad(elevation,cell,0).rg,vec2f(1.,256.))*(255./16.);
    let bed=24.-127.5*textureLoad(relief,cell,0).r;
    return land+min(0.,bed)-subsidence(p);
}
fn ridge_plane(p:vec2f,spacing:f32)->f32{
    let grid=p/spacing;
    let uv=fract(grid);
    let upper=uv.x+uv.y>1.;
    let origin=(floor(grid)+select(0.,1.,upper))*spacing;
    let delta=vec2f(select(spacing,-spacing,upper),0.);
    let weights=select(uv,1.-uv,upper);
    let h=ridge_height(origin);
    return h+dot(weights,vec2f(ridge_height(origin+delta),ridge_height(origin+delta.yx))-h);
}
@vertex fn mountain_grid(@builtin(vertex_index) index:u32)->Mountain{
    let cell=vec2u(index%497u,index/497u);
    let p=round(f.eye.xz/256.)*256.+(vec2f(cell)-248.)*128.;
    var h=ridge_height(p);
    if(((cell.x|cell.y)&1u)!=0u){
        let blend=smoothstep(10500.,12900.,distance(p,f.eye.xz));
        if(blend>0.){h=mix(h,ridge_plane(p,256.),blend);}
    }
    let world=vec3f(p.x,h,p.y);
    return Mountain(f.vp*vec4f(world,1.),world);
}
fn relief_height(uv:vec2f)->f32{
    return dot(textureSampleLevel(elevation,linear_repeat,uv,0.).rg,vec2f(1.,256.))*(255./16.);
}
fn ridge_light(p:vec3f,radius:f32,footprint:f32)->vec3f{
    let uv=p.xz/period+.50048828125;
    let ground=textureSampleLevel(elevation,linear_repeat,uv,0.);
    var slope=(ground.ba*255.-128.)/64.;
    if(footprint<58.){
        let dx=vec2f(1./1024.,0.);
        let fine=vec2f(relief_height(uv-dx)-relief_height(uv+dx),
                       relief_height(uv-dx.yx)-relief_height(uv+dx.yx))/32.;
        slope=mix(fine,slope,smoothstep(12.,58.,footprint));
    }
    let coast=textureSampleLevel(relief,linear_repeat,uv,0.);
    let h=dot(ground.rg,vec2f(1.,256.))*(255./16.);
    let measured=h+min(0.,24.-127.5*coast.r)-subsidence(p.xz);
    let correction=smoothstep(1750.,4500.,max(radius,abs(f.eye.y-p.y)));
    let overhead=smoothstep(.18,.72,f.eye.y/max(1.,radius));
    if(mix(p.y,measured,correction*overhead)<0.){discard;}
    let altitude=max(0.,mix(p.y,measured,correction));
    let region=habitat_at(p.xz);
    let face_normal=normalize(vec3f(slope.x,1.,slope.y));
    let rock=max(smoothstep(340.,720.,altitude+130.*(.5-region.r)),1.-smoothstep(.55,.9,face_normal.y));
    let strata=(p.xz+vec2f(.29,-.63)*p.y+vec2f(72.,-48.)*(region.b-.5))/period;
    let lod=log2(max(.25,footprint)*1024./period);
    let fracture=textureSampleLevel(maps,linear_repeat,strata*15.,16,lod+3.6).rgb*2.-1.;
    let texture_uv=mat2x2f(23.,17.,-17.,23.)*strata;
    let grit=textureSampleLevel(maps,linear_repeat,texture_uv,17,lod+4.45).rgb*2.-1.;
    let face_uv=(p.xz+vec2f(-.65,.24)*p.y+vec2f(-37.,22.)*(region.b-.5))/period;
    let crag=textureSampleLevel(maps,linear_repeat,face_uv*12.,0,lod+3.2).rgb;
    let seams=clamp(dot(pow(crag,vec3f(2.2)),vec3f(1.44,2.31,4.17))-1.,-.68,.58);
    let texture_height=.21*fracture.z+.47*grit.z+.85*seams;
    let relief_strength=mix(.2,.84,rock);
    let normal=normalize(vec3f(slope.x,1.,slope.y)+relief_strength*
        vec3f(fracture.x+.6*grit.x,0.,fracture.y+.6*grit.y));
    let drift=altitude+120.*face_normal.z+135.*(.5-region.a)+185.*texture_height;
    let snow=smoothstep(765.,910.,drift)*smoothstep(.53,.79,face_normal.y+.17*texture_height);
    let grass=mix(vec3f(.132,.109,.057),vec3f(.061,.091,.042),region.r);
    let woods=mix(grass,vec3f(.024,.053,.033),region.g);
    let stone=mix(vec3f(.084,.086,.089),vec3f(.19,.174,.148),face_normal.y);
    let beach=(1.-smoothstep(1.,10.,altitude))*smoothstep(.82,.99,face_normal.y);
    let soil=mix(mix(woods,stone,rock),vec3f(.32,.25,.154),beach);
    let grain=clamp(.8+.43*region.b+texture_height,.38,1.62);
    let albedo=mix(soil*grain,vec3f(.71,.79,.87),snow);
    let open_sky=clamp(.54+.71*region.a+.21*texture_height,.28,1.);
    let fill=vec3f(.30,.40,.54)*sky_fill(face_normal,altitude)*open_sky*(.42+.58*face_normal.y);
    let visibility=dot(illumination(moving(vec3f(p.x,altitude,p.z))),vec2f(.72,.28));
    let shadow=smoothstep(-24.,0.,h-coast.g*2040.);
    let sun=visibility*shadow*saturate(dot(normal,f.key.xyz))*smoothstep(-.19,.16,dot(face_normal,f.key.xyz));
    let direct=mix(vec3f(2.35,1.78,1.28),vec3f(1.93,1.87,1.75),smoothstep(.14,.5,f.key.y));
    let lit=albedo*(fill+direct*sun_at(altitude)*sun);
    let extra=max(0.,length(p-f.eye.xyz)-far_air);
    let haze=1.-exp(-extra*.000048*exp(-altitude*.00055));
    return mix(lit,vec3f(.148,.285,.54)*skylight(altitude),haze);
}
@fragment fn mountain_surface(v:Mountain)->ScenePixel{
    let ray=v.world-f.eye.xyz;
    let radius=length(ray.xz);
    let footprint=max(length(dpdx(v.world)),length(dpdy(v.world)));
    if(v.world.y< -100. || radius<7440. || radius>=31000.){discard;}
    let dist=length(ray);
    var col=ridge_light(v.world,radius,footprint);
    if(radius>23000.){
        col=mix(col,distant_sky(ray/dist),smoothstep(23000.,31000.,radius));
    }
    let uv=v.clip.xy/vec2f(f.right.w,f.up.w);
    return ScenePixel(vec4f(composite(col,uv,min(dist,far_air)),0.),1./v.clip.w);
}
@fragment fn atmosphere(v:Ray)->ScenePixel{
    return background(v);
}
fn background(v:Ray)->ScenePixel{
    let d=normalize(v.direction);
    let uv=v.pos.xy/vec2f(f.right.w,f.up.w);
    let dist=max(.01,f.eye.y)/max(.000001,-d.y);
    if(d.y>=0. || dist>far_air){return ScenePixel(vec4f(composite(distant_sky(d)+solar_disc(d)+stars(d),uv,far_air),0.),0.);}
    let p=f.eye.xz+dist*d.xz;
    let col=sea_color(d,dist,vec3f(p.x,0.,p.y),vec3f(0));
    return ScenePixel(vec4f(composite(col,uv,dist),0.),dist/length(v.direction));
}
fn sea_noise(p:vec2f,cells:vec2f)->f32{
    let q=p*(cells/period);
    let lo=floor(q)-floor(p/period)*cells;
    let hi=select(lo+1.,vec2f(0.),lo+1.>=cells);
    let u=smoothstep(vec2f(0.),vec2f(1.),fract(q));
    return mix(mix(hash(lo),hash(vec2f(hi.x,lo.y)),u.x),mix(hash(vec2f(lo.x,hi.y)),hash(hi),u.x),u.y);
}
fn foam_noise(p:vec2f)->f32{
    return .55*sea_noise(p,vec2f(20480.))+.3*sea_noise(p,vec2f(43622.))+.15*sea_noise(p,vec2f(90112.));
}
fn wave_sample(p:vec2f,cycles:f32,lod:f32)->vec4f{
    return textureSampleLevel(ocean,linear_repeat,p*(cycles/period),lod+log2(cycles/period));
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
    let bed_depth=mix(bed_info.r*127.5-24.+drop,103.5,fade);
    let depth=bed_depth+water_point.y;
    let shore=bed_info.b*255.-96.+drop*2.;
    let offshore=max(0.,shore);
    let incidence_y=abs(d.y+dot(d.xz,state.xy));
    let footprint=pixel/max(.001,max(abs(d.y),incidence_y));
    let lod=log2(max(.001,footprint)*256.);
    let broad=(1.-smoothstep(4000.,12000.,dist))*(1.-smoothstep(12.,76.,footprint));
    let resolved=(1.-smoothstep(590.,4500.,dist))*(1.-smoothstep(.41,4.6,footprint));
    let fine=(1.-smoothstep(320.,1700.,dist))*(1.-smoothstep(.18,1.45,footprint));
    var warp=vec2f(0.);
    var w=vec2f(0.);
    var c=vec2f(0.);
    var slope=state.xy+ripples(p,footprint)*.5;
    let sea=mix(smoothstep(6.,22.,f.storm.y),rain_field(p-f.drift),f.front.x);
    if(broad>0.){
        warp=vec2f(sea_noise(p,vec2f(191.)),sea_noise(p.yx,vec2f(140.)))-.5;
        let centre=p+warp*24.;
        let spread=.25*max(0.,footprint-pixel)*d.xz;
        let band_lod=log2(max(.001,max(pixel,.5*footprint))*256.);
        w=.5*(wave_sample(centre-spread,20.,band_lod).xy+wave_sample(centre+spread,20.,band_lod).xy);
        slope+=w*(.223+.14*sea)*broad;
    }
    let q=p+warp*17.+w*3.;
    let distant=smoothstep(3.,24.,footprint)*(1.-smoothstep(75.,350.,footprint));
    let streak_weight=smoothstep(220.,950.,dist)*(1.-smoothstep(15.,100.,footprint));
    var bands=0.;
    if(streak_weight>0. || distant>0.){
        let drift=p-f.front.zw*f.eye.w*.23+warp*29.;
        let wind_uv=vec2f(drift.x-.25*drift.y,drift.y+.25*drift.x);
        let swath=sea_noise(wind_uv,vec2f(116.,28.))-.5;
        let ribbon=sea_noise(wind_uv,vec2f(408.,60.))-.5;
        bands=streak_weight*mix(ribbon,swath,smoothstep(8.,48.,footprint));
        let chop=sea_noise(wind_uv.yx,vec2f(92.,216.))-.5;
        slope+=vec2f(swath,chop)*distant*(.055+.038*sea);
    }
    let gust=.65+.64*smoothstep(-.47,.48,warp.x-.57*warp.y)+.42*bands;
    if(resolved>0.){
        c=wave_sample(q,138.,lod-.55).zw;
        slope+=c*(.245+.12*sea)*resolved*gust;
    }
    if(fine>0.){
        let rot=mat2x2f(.8,.6,-.6,.8);
        let micro=transpose(rot)*wave_sample(rot*(q+w*3.),515.,lod-.5).zw;
        slope+=micro*.21*fine*gust;
        if(footprint<.29){
            let drift=vec2f(-.26,.18)*f.eye.w;
            let capillary=wave_sample(q+c*.31+drift,1689.,lod).zw;
            slope+=capillary*(.12+.08*sea)*gust*fine*(1.-smoothstep(.035,.29,footprint));
            if(footprint<.045){
                let ripple=rot*(p+drift*.53+capillary*.046);
                let grain=wave_sample(ripple,6185.,lod).zw;
                slope+=transpose(rot)*grain*(.047+.03*sea)*gust*(1.-smoothstep(.005,.045,footprint));
            }
        }
    }
    var foam_cover=0.;
    var crest_light=.44*smoothstep(.14,1.2,water_point.y)*saturate(.5+dot(d,f.key.xyz));
    let surf=breaker_share(shore)*smoothstep(-14.,-1.,shore)*(1.-fade);
    if(surf>0.){
        let wave=shore_wave(p,shore,bed_depth);
        let normal=shore_normal(coast_uv);
        slope*=1.-.54*surf*(1.-smoothstep(0.,2.,depth));
        slope+=normal*wave.tilt*surf*(1.-smoothstep(3.,14.,footprint));
        foam_cover=whitewater(p,shore,wave,footprint,normal)*surf*(.58+.42*bed_info.a);
        crest_light+=surf*smoothstep(.06,1.1,wave.height);
    }
    if((f.epic>0. || fine>0.) && resolved>0.){
        let crosswind=vec2f(-.72,.69);
        let phase=dot(q,vec2f(-1070.,1026.)*(6.2831853/period))-f.eye.w*2.36+warp.y*7.+w.y*6.;
        let breaker=sin(phase)+.32*sin(phase*2.);
        let energy=gust*resolved*max(f.epic,fine)*smoothstep(0.,7.,depth);
        slope+=crosswind*(.027+.04*sea)*breaker*energy;
        let steep=smoothstep(.14,.32,dot(w+c,crosswind))*smoothstep(.68,1.,cos(phase));
        crest_light+=steep*energy*(.23+.41*sea);
        let peak=mix(smoothstep(.12,.85,water_point.y),1.,smoothstep(230.,650.,dist));
        if(steep*peak>0.){
            foam_cover=max(foam_cover,steep*energy*peak*(.047+.53*sea)*smoothstep(.32,.68,foam_noise(q)));
        }
    }
    let n=normalize(vec3f(slope.x,1.,slope.y));
    let r=reflect(d,n);
    let incidence=saturate(dot(-d,n));
    let unresolved=smoothstep(.4,16.,footprint);
    let average_incidence=sqrt(incidence*incidence+unresolved*(.012+.014*sea)*(.95+.8*bands));
    let fresnel=.0204+.9796*pow(1.-saturate(average_incidence),5.)*(1.-.14*sea);
    let variance=(1.-fine*fine)*.36+(1.-resolved*resolved)*.64;
    let rough_sea=variance*gust*(.75+.5*sea);
    let reflected=planar_reflection(d,r,footprint,depth,dist,rough_sea);
    let jet=saturate(-reflected.a);
    var patches=.5;
    if(broad>0.){
        let uv=p+warp*90.;
        patches+=broad*(.68*sea_noise(uv,vec2f(33.))+.32*sea_noise(uv,vec2f(84.))-.5);
    }
    let deep=mix(mix(vec3f(.002,.024,.056),vec3f(.005,.076,.108),patches),vec3f(.013,.041,.054),.74*gloom(0.));
    let thickness_m=max(0.,depth);
    let shelf=exp(-thickness_m*.091);
    var water=deep*(1.+.32*bands)+vec3f(.008,.157,.112)*shelf;
    water+=vec3f(.033,.181,.159)*crest_light;
    let horizon=pow(saturate(dot(d,f.key.xyz)),4.);
    let crest=saturate(8.*dot(-slope,f.key.xz))*saturate(1.+d.y);
    water+=vec3f(.007,.088,.073)*crest*(.24+.76*horizon)*sunlight_here;
    if(depth<35. && dist<5100.){
        let ray=refract(d,n,.7502);
        let path=thickness_m/max(.42,-ray.y);
        let bed_uv=p+ray.xz*path;
        let floor_mat=material(bed_uv*(309./period),6,log2(max(1.,footprint*19.3)));
        let caustic=wave_sample(bed_uv+c*1.4,269.,lod).zw;
        let filaments=min(abs(caustic.x+.065),abs(caustic.y-.04));
        let focus=(1.-smoothstep(.008,.057,filaments))*resolved*light*smoothstep(.1,1.2,path);
        let bed=floor_mat.base*(floor_mat.arm.r+.18*floor_mat.normal.y);
        var bottom=mix(bed*vec3f(1.24,1.32,1.41),vec3f(.46,.39,.265),.54*bed_info.a)*(.84+.76*focus);
        if(f.epic>0.){
            let reef=textureSampleLevel(maps,linear_repeat,bed_uv*(195./period),19,log2(max(1.,footprint*12.2))).rgb;
            let pools=smoothstep(.39,.7,sea_noise(bed_uv,vec2f(443.))+.32*(reef.b-.5))*(1.-.68*bed_info.a);
            let kelp=vec3f(.032,.074,.035)*(.36+1.7*reef.b);
            bottom=mix(bottom*(.57+.86*reef.b),kelp,pools);
            let rays=wave_sample(bed_uv.yx+1.8*w,431.,lod).zw;
            let network=1.-smoothstep(.007,.046,abs(rays.x+caustic.y));
            bottom*=1.+(network+.42*focus)*resolved*light*smoothstep(.12,1.8,path);
        }
        let transmission=exp(-vec3f(.38,.136,.107)*path)*(1.-smoothstep(24.,35.,depth))*(1.-smoothstep(2300.,5100.,dist));
        water=mix(water,bottom,transmission);
    }
    let shadow=(1.-shade_mask)*sunlight_here;
    let scatter=water*(.31*skylight(0.)+.69*light*f.light.rgb)*(1.-.46*jet);
    let sky_filter=mix(vec3f(1.),vec3f(.68,.79,.9),unresolved);
    let sky_visibility=.14+.86*smoothstep(-.22,.07,r.y);
    var col=mix(scatter,reflected.rgb*sky_filter,fresnel*sky_visibility)*(1.-.42*shadow);
    let shine=saturate(dot(r,f.key.xyz));
    let spread=1./(1.+min(18.,6.*footprint)+12.*rough_sea+1.8*sea);
    col+=headlight(water_point,n)*(.012+.05*water+.5*fresnel);
    let facets=1.+.62*bands+.32*streak_weight*clamp(6.*(w.x-w.y),-1.,1.);
    let glint=.047*pow(shine,57.)+.55*pow(shine,625.)+34.*spread*pow(shine,10240.*spread)*facets;
    col+=vec3f(1.,.89,.74)*f.light.rgb*glint*(1.-abs(reflected.a))*light;
    col=mix(col,surf_light(light),foam_cover);
    if(sea>0. && broad>0. && offshore>40. && dist>230.){
        // Whitecaps ride the steepest crests and drift downwind.
        let q=p+vec2f(3.,-5.)*f.eye.w*.6+w*30.;
        let ridge=1.-abs(2.*sea_noise(q,vec2f(901.,2785.))-1.);
        let group=smoothstep(.5,.78,sea_noise(q+226.,vec2f(508.)));
        let detail=1.-smoothstep(.8,6.,footprint);
        let cap=sea*group*smoothstep(.84,.98,ridge)*broad*detail*smoothstep(230.,650.,dist)*smoothstep(40.,82.,offshore);
        if(cap>.01){
            let froth=smoothstep(.36,.62,foam_noise(q+f.eye.w*.32));
            col=mix(col,surf_light(light)*.8,.7*cap*mix(.3,froth,detail));
        }
    }
    if(state.z>.005){
        let foam_uv=p+1.8*(c+w)+state.xy*.65-f.front.zw*f.eye.w*.03;
        let torn=sea_noise(foam_uv,vec2f(3100.,1570.))-.5;
        let froth=foam_noise(foam_uv+.4*torn+f.eye.w*.13);
        let bubbles=sea_noise(foam_uv-f.eye.w*.209,vec2f(109773.));
        let much=saturate(state.z);
        let uneven=exp(.8*(torn/.33-.4));
        let lace=mix(uneven,1.,much)*much;
        let cover=saturate(lace*(.12+1.2*smoothstep(.36,.7,froth*.63+bubbles*.37+.12*much)));
        let white=vec3f(.84,1.02,1.12)*(.32*skylight(0.)+.75*light*f.light.rgb)*(.6+.7*froth);
        col=mix(col,white,cover);
    }
    if(f.water.w>0. && f.impact.y==0.){
        let delta=water_point-f.model[3].xyz;
        let along=dot(delta,f.model[2].xyz);
        let across=abs(dot(delta,f.model[0].xyz));
        if(along>6. && along<38. && across<10.){
            let tail=along-6.;
            let reach=smoothstep(0.,4.,tail)*(1.-smoothstep(12.,32.,tail));
            let uv=vec2f(across,along-f.eye.w*16.);
            let grain=noise(uv*vec2f(7.,.73)+w*2.);
            let wash=reach*f.water.w*smoothstep(.1,1.2,depth);
            let radius=(across-1.04)/(.72+.12*tail);
            let streak=exp(-radius*radius);
            let fan=(across-1.-.32*tail)/(.65+.09*tail);
            let spray=exp(-fan*fan)*smoothstep(.39,.74,grain);
            col=mix(col,surf_light(light),wash*(.29*spray+.15*streak*grain));
            col+=vec3f(1.,.39,.105)*streak*wash*(.06+.24*augmentation())*grain;
        }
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
fn terrain_scan(uv:vec2f,layer:i32,dx:vec2f,dy:vec2f)->Material{
    var scan=ground(uv,layer,dx,dy);
    let span=min(dot(dx,dx),dot(dy,dy));
    if(f.detail_layers>=4. && span<.000004){
        let detail=textureSampleGrad(detail_maps,linear_repeat,uv,3,dx,dy).rgb;
        let fade=1.-smoothstep(.00000025,.000004,span);
        scan.base*=max(.15,1.+(detail[layer/3]*2.-1.)*1.18*fade);
    }
    return scan;
}
struct SurfacePatches {
    a:vec2f, b:vec2f, c:vec2f, weights:vec3f,
}
fn patch_offset(cell:vec2f)->vec2f{
    return vec2f(hash(cell),hash(cell.yx+vec2f(17.3,49.1)));
}
fn surface_patches(uv:vec2f)->SurfacePatches{
    let grid=mat2x2f(.93,.34,-.76,.79)*uv*1.63;
    let cell=floor(grid);
    let local=fract(grid);
    let upper=local.x+local.y>1.;
    let pair=select(local,1.-local,upper);
    let corner=select(cell,cell+1.,upper);
    let step=select(1.,-1.,upper);
    let w=vec3f(1.-pair.x-pair.y,pair);
    return SurfacePatches(uv+patch_offset(corner),uv+patch_offset(corner+vec2f(step,0.)),
        uv+patch_offset(corner+vec2f(0.,step)),w*w/dot(w,w));
}
fn scattered_scan(uv:vec2f,layer:i32,dx:vec2f,dy:vec2f)->Material{
    let patches=surface_patches(uv);
    let w=patches.weights;
    let a=terrain_scan(patches.a,layer,dx,dy);
    let b=terrain_scan(patches.b,layer,dx,dy);
    let c=terrain_scan(patches.c,layer,dx,dy);
    return Material(a.base*w.x+b.base*w.y+c.base*w.z,
        normalize(a.normal*w.x+b.normal*w.y+c.normal*w.z),a.arm*w.x+b.arm*w.y+c.arm*w.z);
}
fn bump_at(uv:vec2f,layer:i32,dx:vec2f,dy:vec2f)->vec2f{
    return textureSampleGrad(maps,linear_repeat,uv,layer+1,dx,dy).xy*2.-1.;
}
fn detail_scan(uv:vec2f,layer:i32,dx:vec2f,dy:vec2f,span:f32)->vec3f{
    return textureSampleGrad(maps,linear_repeat,uv/span,layer,dx/span,dy/span).rgb*2.-1.;
}
fn land_light(color:vec3f,n:vec3f,beam:f32,y:f32)->vec3f{
    let fill=vec3f(.29,.40,.56)*(.42+.58*n.y)*sky_fill(n,y);
    return color*(fill+vec3f(2.35,1.8,1.22)*sun_at(y)*saturate(dot(n,f.key.xyz))*beam);
}

fn landscape(p:vec3f,n:vec3f,view:vec3f,dist:f32,beam:f32,px:vec3f,py:vec3f,habitat_data:vec4f,horizon:vec2f)->vec3f{
    let region=biomes(p,n,habitat_data);
    let d=dist/f.scenery_scale;
    let footprint=max(length(px),length(py));
    let sky=sky_fill(n,p.y);
    let sunlight=sun_at(p.y);
    let bounce=horizon.y*mix(vec3f(.73,.78,.49),vec3f(1.05,.97,.87),smoothstep(260.,710.,p.y));
    var ambient=sky*(vec3f(.32,.425,.565)*horizon.x+bounce*.5)+bounce*.68*sunlight*(1.-gloom(p.y));
    var sun=beam;
    var albedo=region.base;
    if(p.y>6. && p.y<650. && region.woodland>0.){
        let uv=p.xz/period+.5;
        let lod=clamp(log2(max(1.,footprint*.19)),0.,4.);
        let crown=textureSampleLevel(canopy_height,linear_repeat,uv,lod).r;
        let canopy=smoothstep(.04,.72,crown);
        let overhead=saturate(dot(n,f.key.xyz)/max(.2,n.y));
        let reach=f.key.xz/(period*max(.27,overhead));
        let shadow=max(textureSampleLevel(canopy_height,linear_repeat,uv+reach*5.,lod).r,
                       textureSampleLevel(canopy_height,linear_repeat,uv+reach*10.,lod).r);
        let far=smoothstep(550.,1850.,d);
        let woods=smoothstep(0.,.12,region.woodland);
        let stand=textureSampleLevel(canopy_height,linear_repeat,uv, max(2.4,lod)).r;
        let connected=smoothstep(.035,.35,stand)*far*woods;
        let shade=mix(smoothstep(.06,.62,shadow),.42+.32*canopy,connected);
        sun*=1.-.81*shade*woods;
        ambient*=1.-.52*canopy*(1.-far)*woods;
        albedo=mix(albedo,vec3f(.039,.074,.033)*(.74+.48*canopy+.32*region.warp),connected);
    }
    let distant=albedo*(ambient*(.42+.58*n.y)+vec3f(2.35,1.8,1.22)*sunlight*saturate(dot(n,f.key.xyz))*sun);
    if(f.eye.y<0. || d>=3650.){return distant;}
    let visibility=(1.-smoothstep(1780.,3650.,d))*(1.-smoothstep(8.,25.,footprint));
    if(visibility<=0.){return distant;}
    let close=(1.-smoothstep(240.,910.,d))*(1.-smoothstep(.73,4.3,footprint));
    let q=p+vec3f(41.,12.,29.)*region.warp;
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
            let rock=terrain_scan(uv/122.,0,dx/122.,dy/122.);
            let strata=mat2x2f(.93,.37,-.37,.93);
            let bedding=transpose(strata)*bump_at(strata*uv.yx/427.,0,strata*dx.yx/427.,strata*dy.yx/427.);
            var tilt=rock.normal.xy+.97*bedding.yx;
            var ratio=rock.base*vec3f(4.32,6.94,12.5);
            if(f.epic>0.){
                let fault=detail_scan(strata*uv,16,strata*dx,strata*dy,265.);
                let crags=detail_scan(uv,17,dx,dy,68.);
                let fracture=.59*fault.z+.41*crags.z;
                tilt+=transpose(strata)*fault.xy*.89+.72*crags.xy;
                ratio*=max(.31,1.+fracture);
                arm.r-=w*.38*max(0.,-fracture);
                grain+=w*region.snow*vec3f(.52*min(fracture+.09,0.));
            }
            if(close>0.){
                let fine=terrain_scan(uv.yx/14.,0,dx.yx/14.,dy.yx/14.);
                tilt+=.7*close*fine.normal.yx;
                ratio*=mix(1.,clamp(dot(fine.base,vec3f(2.2)),.51,1.6),close*.74);
                let chips=micro_surface(17,uv*.61,dx*.61,dy*.61);
                tilt+=.51*chips.xy;
                ratio*=1.+.34*chips.z;
            }
            ratio*=clamp(1.+.78*bedding.y,.5,1.5);
            grain+=w*(clamp(ratio,vec3f(.32),vec3f(2.3))-1.)*(1.-.89*region.snow);
            arm+=w*(rock.arm-vec3f(.95,.85,0.));
            if(axis==0){bump+=w*vec3f(0.,tilt.y,tilt.x);}
            else if(axis==1){bump+=w*vec3f(tilt.x,0.,-tilt.y);}
            else{bump+=w*vec3f(tilt.x,tilt.y,0.);}
        }
    }
    if(region.weights.y>.01){
        let grass=scattered_scan(q.xz/97.,3,px.xz/97.,py.xz/97.);
        var tint=clamp(dot(grass.base,vec3f(3.28)),.47,1.61);
        var tilt=grass.normal.xy;
        let debris=smoothstep(.12,.32,1.-n.y+region.warp*.16)*smoothstep(28.,105.,p.y);
        albedo=mix(albedo,vec3f(.155,.137,.112),region.weights.y*debris*smoothstep(.71,1.32,tint));
        if(f.epic>0.){
            let rock=detail_scan(q.xz,17,px.xz,py.xz,229.);
            let scrub=detail_scan(p.xz,18,px.xz,py.xz,37.);
            let exposure=smoothstep(.04,.48,1.-n.y+region.warp*.28+rock.z*.18);
            tilt+=.42*scrub.xy+rock.xy*(.37+.65*exposure);
            tint*=max(.38,1.+.54*rock.z+.37*scrub.z);
            let scree=exposure*smoothstep(.29,.8,rock.z);
            albedo=mix(albedo,vec3f(.18,.16,.134),region.weights.y*scree);
            if(close>0.){
                let blades=detail_scan(p.zx,18,px.zx,py.zx,3.1);
                tilt+=.64*blades.yx*close;
                tint*=1.+.65*blades.z*close;
            }
        }
        if(close>0.){
            let rot=mat2x2f(.8,.6,-.6,.8);
            let turf=scattered_scan(rot*p.xz/12.,3,rot*px.xz/12.,rot*py.xz/12.);
            tilt+=close*transpose(rot)*turf.normal.xy;
            tint*=mix(1.,clamp(dot(turf.base,vec3f(3.28)),.58,1.54),close*.72);
            let leaves=micro_surface(18,p.xz*.67,px.xz*.67,py.xz*.67);
            tilt+=.58*leaves.xy;
            tint*=1.+.51*leaves.z;
        }
        let w=region.weights.y;
        grain+=w*(tint-1.);
        arm+=w*(vec3f(.63+.37*grass.arm.r,grass.arm.gb)-vec3f(.95,.85,0.));
        bump+=w*vec3f(tilt.x,0.,-tilt.y);
    }
    if(region.weights.z>.01){
        let sand=scattered_scan(p.xz/53.,6,px.xz/53.,py.xz/53.);
        let w=region.weights.z;
        let ripples=sin(6.5*region.shore+2.6*noise(p.xz*.35))*(1.-smoothstep(.1,.55,footprint));
        grain+=w*(clamp(dot(sand.base,vec3f(6.7)),.52,1.6)-1.)*.3+w*ripples*.047;
        arm+=w*(sand.arm-vec3f(.95,.85,0.));
        bump+=.45*w*vec3f(sand.normal.x,0.,-sand.normal.y);
        if(close>0.){
            let shells=terrain_scan(p.zx/4.7,6,px.zx/4.7,py.zx/4.7);
            let grit=micro_surface(19,p.xz*1.4,px.xz*1.4,py.xz*1.4);
            grain+=w*(.41*close*(clamp(dot(shells.base,vec3f(6.7)),.5,1.6)-1.)+.32*grit.z);
            let slope=close*.48*shells.normal.yx+.46*grit.xy;
            bump+=w*vec3f(slope.x,0.,-slope.y);
            if(footprint<.055){
                let grains=micro_surface(19,p.zx*6.2,px.zx*6.2,py.zx*6.2);
                grain+=w*.42*grains.z;
                bump+=w*.41*vec3f(grains.y,0.,-grains.x);
            }
        }
        if(f.epic>0.){
            let tidal=detail_scan(p.xz,19,px.xz,py.xz,84.);
            let cobbles=detail_scan(p.zx,17,px.zx,py.zx,11.);
            let ledge=smoothstep(.42,.81,noise(p.xz/37.)+.36*tidal.z)*(1.-.81*w);
            let crust=w*(.25+.75*ledge);
            albedo=mix(albedo,vec3f(.121,.099,.068),.75*w*ledge);
            bump+=crust*vec3f(tidal.x+cobbles.y,0.,-tidal.y-cobbles.x);
            grain+=crust*(.48*tidal.z+.36*cobbles.z);
        }
    }
    let normal=normalize(n+mix(.74,.13,region.snow)*(bump-dot(n,bump)*n));
    let blades=smoothstep(.22,.72,region.weights.y)*(1.-f.sky.z);
    let rough=clamp(max(arm.g*(1.-.58*region.wet),.92*blades),.19,1.);
    let nl=saturate(dot(normal,f.key.xyz))*smoothstep(-.17,.21,dot(n,f.key.xyz));
    let fill=ambient*(.42+.58*normal.y);
    let color=albedo*max(grain,vec3f(.12));
    let reflected=sunlight_brdf(color,normal,view,rough,arm.b,nl,sunlight);
    let diffuse_grass=color*vec3f(2.45,1.87,1.26)*sunlight*nl;
    var lit=color*(fill*mix(arm.r,1.,region.snow)+headlight(p,normal))+sun*mix(reflected,diffuse_grass,.92*blades);
    return mix(distant,lit,visibility);
}
fn sunlight_brdf(base:vec3f,normal:vec3f,view:vec3f,rough:f32,metal:f32,nl:f32,sun:vec3f)->vec3f{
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
    return vec3f(2.45,1.87,1.4)*sun*nl*(diffuse+distribution*masking*fresnel*smoothstep(0.,.3,nv));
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
    if(id==0u){
        var local=p;
        var normal=n;
        if(params.x==1u){
            let pole=sign(p.z)*1600.;
            let along=p.z-pole;
            let wind=normalize(f.front.zw+vec2f(.001,0.));
            let turn=mat2x2f(vec2f(wind.y,-wind.x),wind);
            let wave=.045*along*sin(6.*f.eye.w-2.4*along);
            let offset=turn*vec2f(p.x+wave,along);
            local=vec3f(-78.+offset.x,p.y-.068*along*along*(1.-smoothstep(2.,14.,f.storm.y)),pole+offset.y);
            let axis=turn*n.xz;
            normal=vec3f(axis.x,n.y,axis.y);
        }
        let point=local+vec3f(f.field.x-f.region.x,8.,-f.region.y);
        return Varyings(f.vp*vec4f(point,1),point,normal,c,local,uv,t,vec3f(32.,0.,0.));
    }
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
        var point=origin+deck_motion(p,params.w,origin,index);
        if(id==27u && params.w==6u){
            let across=normalize(vec2f(1.,.151));
            let side=sign(dot(p.xz,across));
            let extension=p.y-19.3;
            point+=vec3f(across.x*side*.8,-1.,across.y*side*.8)*extension;
        }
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
    let radius=distance(local.xz+offset,f.eye.xz);
    if(radius>5550. && p.y> -124.){
        local.y=mix(local.y,ridge_plane(local.xz+offset,128.),smoothstep(5550.,7050.,radius));
    }
    let point=local+vec3f(offset.x,0.,offset.y);
    return Varyings(f.vp*vec4f(point,1),point,normal,c,local,c.rg,habitat_at(p.xz),vec3f(0));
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
    if(v.params.x==32.){
        let panel=dot(p,vec3f(1.,.05,1.));
        let ribs=.045*cos(panel*14.)*(1.-smoothstep(.05,.37,footprint));
        let paint=pow(v.color.rgb,vec3f(2.2))*(.86+.18*noise(p.xz*.32)+ribs);
        let sun=direct_light(v.world)*aircraft_shadow(v.world+.04*n);
        let fill=vec3f(.33,.42,.55)*skylight(h)*(.65+.35*n.y);
        let lit=paint*(fill+headlight(v.world,n))+sun*sunlight_brdf(paint,n,view,.58,.08,saturate(dot(n,f.key.xyz)),sun_at(h));
        var contact=.62+.38*smoothstep(0.,.85,p.y);
        let bay=abs(abs(p.z)-1750.);
        if(bay<29.2 && p.x>179. && p.x<218.2 && abs(n.y)<.5){
            contact*=1.-.42*smoothstep(10.,12.,p.y);
            if(p.x<180.1 && bay<25.5 && p.y<10.){
                contact*=1.-.56*smoothstep(8.,10.,p.y);
            }
        }
        return mix(lit*contact,mist_light(),tile_fade(v.world.xz));
    }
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
        if((is_ship || f.impact.y>0.) && h<0. && (f.eye.y<0. || dist>1400.)){discard;}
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
                default: {surface_maps=paint_maps(detail_maps,v.uv,dx,dy);}
            }
            if(is_ship && finish!=10. && f.detail_layers>=5.){
                let hull=finish==11.;
                let scale=select(vec2f(.25),vec2f(.5,.125),hull);
                let offset=select(vec2f(.5,.75),vec2f(0.,.75),hull);
                let shift=select(vec2f(.25,0.),vec2f(0.,.125),hull);
                surface_maps=ship_finish(surface_maps,v.uv,dx,dy,scale,offset,shift,false);
            }
            paint*=surface_maps.base;
            if(is_ship && v.color.a<.9){paint=hostile_livery(paint,p,finish);}
            let t=normalize(v.tangent.xyz-n*dot(v.tangent.xyz,n));
            n=normalize(mat3x3f(t,cross(n,t)*v.tangent.w,n)*surface_maps.normal);
            arm*=surface_maps.arm;
            let deck_top=finish==10. && n.y>.65;
            if(deck_top && max(dot(px.xz,px.xz),dot(py.xz,py.xz))<.01){
                let grit=micro_surface(14,p.xz*.5,px.xz*.5,py.xz*.5);
                let roller=micro_surface(15,p.xz*.72,px.xz*.72,py.xz*.72);
                let coating=1.-smoothstep(.25,.7,arm.b);
                let slope=(.69*grit.xy+.88*roller.xy)*coating;
                n=normalize(n+vec3f(slope.x,0.,slope.y));
                paint*=1.+.44*grit.z*coating;
                arm.g=clamp(arm.g+.15*grit.z*coating,.18,1.);
            }else if(!deck_top){
                let repeats=select(8.,32.,finish==11.);
                let coat=micro_surface(13,v.uv*repeats,dx*repeats,dy*repeats);
                let pores=micro_surface(13,v.uv.yx*64.,dx.yx*64.,dy.yx*64.);
                let tooth=coat.xy+.44*pores.yx;
                n=normalize(n+t*tooth.x+cross(n,t)*v.tangent.w*tooth.y);
                paint*=1.-.095*coat.z;
                arm.g=clamp(arm.g+.21*coat.z+.105*pores.z,.12,1.);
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
        let sunlight=sun_at(h);
        let sky=vec3f(.31,.443,.62)*sky_fill(n,h)*mix(vec3f(1.),f.sky_rise.rgb,smoothstep(0.,600.,h));
        let ground=vec3f(.072,.125,.16)*skylight(h);
        let fill=mix(ground,sky,.5+.5*n.y);
        let f0=mix(vec3f(.04),paint,arm.b);
        let fresnel=mix(f0,max(f0,vec3f(1.-roughness)),edge);
        col=arm.r*(paint*(1.-arm.b)*fill+fresnel*environment);
        col+=beam*sunlight_brdf(paint,n,view,roughness,arm.b,nl,sunlight);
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
            col+=warm*sunlight*beam*(6.*polish*pow(spec,900.*polish)+.21*pow(spec,26.));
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
            let liner=.12+.06*vane+.035*cos(76.*r);
            let hot=incandescence(f.look.w);
            let amber=vec3f(hot.r,.34*hot.r+.4*hot.g,.045*hot.r+.6*hot.b);
            let metal=amber*(liner+ring*(1.15+.5*vane));
            let flame=vec3f(1.,.44,.105)*burn*2.2*(liner+1.16*ring);
            let core=metal+flame;
            col=vec3f(.012,.015,.021)+core*(1.-smoothstep(.42,.59,r));
        }
        if(finish==4.){
            let rib=.5+.5*cos(48.*atan2(q.x,q.y))*(1.-smoothstep(.035,.105,footprint));
            let ring=.68+.2*rib+.12*cos(59.*p.z);
            let exit=smoothstep(6.1,7.,p.z);
            col=ring*(vec3f(.034,.039,.053)*exit+incandescence(f.look.w*mix(.84,.52,exit))
                +vec3f(1.,.31,.06)*burn*(.64-.57*exit));
        }
        if(finish==8.){
            let stator=incandescence(f.look.w);
            col+=.27*vec3f(stator.r,.27*stator.r+.5*stator.g,stator.b);
        }
        if(finish==9.){col+=incandescence(f.look.w*mix(.42,.32,smoothstep(6.3,6.97,p.z)));}
        if(!is_ship && !bandit && finish>=0. && f.impact.y>0.){
            if(finish==5. || finish==7.){col=vec3f(.01);}
            let grime=noise(p.xz*1.32)+.44*noise(p.xy*7.);
            let char=smoothstep(.04,1.4,f.impact.x)*smoothstep(.21,1.19,grime+.21*p.z/6.+f.scar.w*.48);
            col*=1.-char*(.25*f.impact.w+.73*f.scar.w);
        }
        if(f.scar.z>0. && finish==10. && n.y>.6){
            col=scar_surface(col,v.world,1.);
        }
    }else{
        let radius=distance(f.eye.xz,v.world.xz);
        if(radius>=7440. || h< -100. || (h<0. && radius<4800.)){discard;}
        let field=v.world.xz+f.region-vec2f(f.field.x,0.);
        let edge=max(abs(field.x)-208.,abs(field.y)-f.field.y-84.);
        var verge=100.;
        if(edge<100.){
            verge=pavement_distance(field)+.36*(noise(field*.51)-.5);
        }
        let blend=smoothstep(1600.,3650.,dist/f.scenery_scale)*smoothstep(8.,96.,verge);
        if(blend>=1. || h<0.){return ridge_light(v.world,radius,max(length(px),length(py)));}
        let ground_light=direct_light(v.world)*aircraft_shadow(v.world)*airfield_shadow(field);
        let aa=clamp(.48*footprint,.12,2.5);
        let paved=1.-smoothstep(-aa,aa,verge);
        if(paved<1.){
            col=landscape(p,n,view,dist,ground_light,px,py,v.tangent,v.uv);
            if(verge<28.){
                let dry=noise(field*vec2f(.14,.045));
                let shoulder=1.-smoothstep(.2,2.+4.*dry,verge);
                let cut=1.-smoothstep(3.,14.+12.*dry,verge);
                col*=mix(vec3f(1.),vec3f(1.09,1.04,.87),cut);
                col=mix(col,land_light(vec3f(.163,.135,.094)*(.65+.68*dry),n,ground_light,h),shoulder*.68);
            }
        }
        if(paved>0.){
            col=mix(col,airfield(field,view,ground_light,px,py),paved);
        }
        if(f.sky.z>0. && f.eye.y>=0. && dist<2500.){
            let wet=wet_ground(col,v.world,n,view,footprint,paved);
            col=mix(wet,col,smoothstep(1500.,2500.,dist));
        }
        col*=yard_contact(field);
        if(f.scar.z>0.){col=scar_surface(col,v.world,paved);}
        if(blend>0.){
            col=mix(col,ridge_light(v.world,radius,max(length(px),length(py))),blend);
        }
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
    if(v.world.y<0.){discard;}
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
    let color=vec4f(rgb,0.);
    return ScenePixel(color,select(1.,-1.,v.color.a>0. && v.params.x>=0. && v.params.x<10.)/v.clip.w);
}
