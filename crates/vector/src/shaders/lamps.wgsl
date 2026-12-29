// Lights the jet carries. They come on at night and under a dark storm.

fn lamp_power()->f32{
    if(f.scene.impact.y>0.){return 0.;}
    return max(f.light.w,.55*gloom(f.model[3].y));
}

fn lamp_origin()->vec3f{
    return (f.model*vec4f(0.,-.45,-7.4,1.)).xyz;
}

// Straight ahead and a little down, toward the ground of a landing approach.
fn lamp_axis()->vec3f{
    return normalize(-f.model[2].xyz-.055*f.model[1].xyz);
}

// Headlight reaching a surface. A flat runway barely faces the lamp, so part of
// the light ignores the angle, as paint and wet ground scatter it back.
fn local_light(p:vec3f,n:vec3f)->vec3f{
    let power=lamp_power();
    if(power<=0.){return vec3f(0.);}
    let v=p-lamp_origin();
    let s=dot(v,lamp_axis());
    if(s<=0. || s>2200.){return vec3f(0.);}
    let spread=max(0.,dot(v,v)-s*s)/(s*s);
    let cone=exp(-spread/.022)+.12*exp(-spread/.16);
    let fall=smoothstep(0.,5.,s)*exp(-s/900.)/(1.+s*s/72000.);
    let facing=.3+.7*saturate(-dot(n,v)/length(v));
    return vec3f(1.,.94,.8)*3.2*power*cone*fall*facing;
}

// Haze and rain show the beam itself, at its closest point to the view ray.
fn light_shafts(uv:vec2f,dist:f32)->vec3f{
    let power=lamp_power();
    if(power<=0.){return vec3f(0.);}
    let clip=uv*vec2f(2.,-2.)+vec2f(-1.,1.);
    let d=normalize(f.look.xyz+clip.x*f.right.xyz+clip.y*f.up.xyz);
    let a=lamp_axis();
    let w=f.eye.xyz-lamp_origin();
    let b=dot(d,a);
    // From the nose, the beam would only veil the view.
    let aside=smoothstep(5.,13.,length(w));
    if(aside<=0.){return vec3f(0.);}
    let t=clamp((b*dot(a,w)-dot(d,w))/max(.00002,1.-b*b),0.,dist);
    let s=max(0.,dot(w+t*d,a));
    if(s<=0.){return vec3f(0.);}
    let miss=w+t*d-s*a;
    let radius=.3+.12*s;
    let glow=exp(-dot(miss,miss)/(radius*radius))*exp(-s/70.)*.3/(.3+.03*s);
    return vec3f(1.,.94,.8)*power*glow*aside*smoothstep(0.,1.5,s)*(.10+.22*f.sky.y);
}

// Instrument glow inside the canopy, strongest just above the panel.
fn cabin_light(p:vec3f)->vec3f{
    let d=p-vec3f(0.,.62,-4.5);
    return vec3f(1.,.62,.3)*f.light.w*(.5*exp(-1.4*dot(d,d)));
}
