use image::{DynamicImage, Rgba, RgbaImage};
use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CubeFace { PositiveX, NegativeX, PositiveY, NegativeY, PositiveZ, NegativeZ }

impl CubeFace {
    pub const ALL: [Self; 6] = [
        Self::PositiveX, Self::NegativeX, Self::PositiveY,
        Self::NegativeY, Self::PositiveZ, Self::NegativeZ,
    ];

    pub fn suffix(self) -> &'static str {
        match self {
            Self::PositiveX => "px", Self::NegativeX => "nx",
            Self::PositiveY => "py", Self::NegativeY => "ny",
            Self::PositiveZ => "pz", Self::NegativeZ => "nz",
        }
    }
}

/// Maps face-local coordinates in [-1, 1] to a normalized world direction.
/// Convention: +Y is up, +Z is forward, +X is right.
pub fn face_direction(face: CubeFace, s: f32, t: f32) -> [f32; 3] {
    let (x, y, z) = match face {
        CubeFace::PositiveX => (1.0, -t, -s),
        CubeFace::NegativeX => (-1.0, -t, s),
        CubeFace::PositiveY => (s, 1.0, t),
        CubeFace::NegativeY => (s, -1.0, -t),
        CubeFace::PositiveZ => (s, -t, 1.0),
        CubeFace::NegativeZ => (-s, -t, -1.0),
    };
    let length = (x * x + y * y + z * z).sqrt();
    [x / length, y / length, z / length]
}

/// Converts a normalized direction to equirectangular UV coordinates.
pub fn direction_to_equirect_uv(direction: [f32; 3]) -> [f32; 2] {
    let longitude = direction[2].atan2(direction[0]);
    let latitude = direction[1].clamp(-1.0, 1.0).asin();
    [
        (0.5 + longitude / (2.0 * PI)).rem_euclid(1.0),
        (0.5 - latitude / PI).clamp(0.0, 1.0),
    ]
}

fn sample_bilinear(image: &RgbaImage, u: f32, v: f32) -> Rgba<u8> {
    let width = image.width() as f32;
    let height = image.height() as f32;
    let x = u.rem_euclid(1.0) * width - 0.5;
    let y = v.clamp(0.0, 1.0) * (height - 1.0);
    let x0 = x.floor();
    let y0 = y.floor();
    let tx = x - x0;
    let ty = y - y0;
    let wrap_x = |value: f32| (value as i64).rem_euclid(image.width() as i64) as u32;
    let clamp_y = |value: f32| value.clamp(0.0, height - 1.0) as u32;
    let p00 = image.get_pixel(wrap_x(x0), clamp_y(y0));
    let p10 = image.get_pixel(wrap_x(x0 + 1.0), clamp_y(y0));
    let p01 = image.get_pixel(wrap_x(x0), clamp_y(y0 + 1.0));
    let p11 = image.get_pixel(wrap_x(x0 + 1.0), clamp_y(y0 + 1.0));
    let mut out = [0_u8; 4];
    for channel in 0..4 {
        let top = p00[channel] as f32 * (1.0 - tx) + p10[channel] as f32 * tx;
        let bottom = p01[channel] as f32 * (1.0 - tx) + p11[channel] as f32 * tx;
        out[channel] = (top * (1.0 - ty) + bottom * ty).round().clamp(0.0, 255.0) as u8;
    }
    Rgba(out)
}

/// Converts a 2:1 equirectangular image into six square RGBA cubemap faces.
pub fn equirectangular_to_cubemap(
    panorama: &DynamicImage,
    face_size: u32,
) -> Result<[(CubeFace, RgbaImage); 6], String> {
    if face_size == 0 {
        return Err("Cubemap face size must be greater than zero".into());
    }
    let (width, height) = (panorama.width(), panorama.height());
    if width != height.saturating_mul(2) {
        return Err(format!("Expected a 2:1 equirectangular panorama, received {width}x{height}"));
    }

    let source = panorama.to_rgba8();
    let mut faces = Vec::with_capacity(6);
    for face in CubeFace::ALL {
        let mut output = RgbaImage::new(face_size, face_size);
        for y in 0..face_size {
            for x in 0..face_size {
                let s = 2.0 * (x as f32 + 0.5) / face_size as f32 - 1.0;
                let t = 2.0 * (y as f32 + 0.5) / face_size as f32 - 1.0;
                let uv = direction_to_equirect_uv(face_direction(face, s, t));
                output.put_pixel(x, y, sample_bilinear(&source, uv[0], uv[1]));
            }
        }
        faces.push((face, output));
    }
    faces.try_into().map_err(|_| "Internal cubemap face count error".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn face_centres_point_in_expected_directions() {
        let expected = [
            (CubeFace::PositiveX, [1.0, 0.0, 0.0]),
            (CubeFace::NegativeX, [-1.0, 0.0, 0.0]),
            (CubeFace::PositiveY, [0.0, 1.0, 0.0]),
            (CubeFace::NegativeY, [0.0, -1.0, 0.0]),
            (CubeFace::PositiveZ, [0.0, 0.0, 1.0]),
            (CubeFace::NegativeZ, [0.0, 0.0, -1.0]),
        ];
        for (face, direction) in expected {
            let actual = face_direction(face, 0.0, 0.0);
            for axis in 0..3 { assert!((actual[axis] - direction[axis]).abs() < 1e-6); }
        }
    }

    #[test]
    fn equirectangular_conversion_produces_six_square_faces() {
        let source = DynamicImage::ImageRgba8(RgbaImage::from_fn(64, 32, |x, y| {
            Rgba([x as u8 * 4, y as u8 * 8, 120, 255])
        }));
        let faces = equirectangular_to_cubemap(&source, 16).unwrap();
        assert_eq!(faces.len(), 6);
        for (index, (face, image)) in faces.iter().enumerate() {
            assert_eq!(*face, CubeFace::ALL[index]);
            assert_eq!(image.dimensions(), (16, 16));
        }
    }

    #[test]
    fn rejects_non_equirectangular_dimensions() {
        let source = DynamicImage::ImageRgba8(RgbaImage::new(64, 64));
        assert!(equirectangular_to_cubemap(&source, 16).is_err());
    }

    #[test]
    fn rejects_zero_face_size() {
        let source = DynamicImage::ImageRgba8(RgbaImage::new(64, 32));
        assert!(equirectangular_to_cubemap(&source, 0).is_err());
    }
}

/// Float-preserving HDR projection. Pixel values are not clamped to the LDR range.
pub fn equirectangular_to_cubemap_float(panorama: &DynamicImage, face_size: u32) -> Result<[(CubeFace, image::Rgb32FImage); 6], String> {
 if face_size==0{return Err("Cubemap face size must be greater than zero".into());}
 let (w,h)=(panorama.width(),panorama.height()); if w!=h.saturating_mul(2){return Err(format!("Expected a 2:1 equirectangular panorama, received {w}x{h}"));}
 let src=panorama.to_rgb32f();
 let sample=|u:f32,v:f32|{let sw=src.width() as f32;let sh=src.height() as f32;let x=u.rem_euclid(1.0)*sw-0.5;let y=v.clamp(0.0,1.0)*(sh-1.0);let x0=x.floor();let y0=y.floor();let tx=x-x0;let ty=y-y0;let wx=|n:f32|(n as i64).rem_euclid(src.width() as i64) as u32;let cy=|n:f32|n.clamp(0.0,sh-1.0) as u32;
 let p00=src.get_pixel(wx(x0),cy(y0));let p10=src.get_pixel(wx(x0+1.0),cy(y0));let p01=src.get_pixel(wx(x0),cy(y0+1.0));let p11=src.get_pixel(wx(x0+1.0),cy(y0+1.0));let mut o=[0.0;3];for c in 0..3{let a=p00[c]*(1.0-tx)+p10[c]*tx;let b=p01[c]*(1.0-tx)+p11[c]*tx;o[c]=a*(1.0-ty)+b*ty;}image::Rgb(o)};
 let mut faces=Vec::with_capacity(6);for face in CubeFace::ALL{let mut out=image::Rgb32FImage::new(face_size,face_size);for y in 0..face_size{for x in 0..face_size{let s=2.0*(x as f32+0.5)/face_size as f32-1.0;let t=2.0*(y as f32+0.5)/face_size as f32-1.0;let uv=direction_to_equirect_uv(face_direction(face,s,t));out.put_pixel(x,y,sample(uv[0],uv[1]));}}faces.push((face,out));}
 faces.try_into().map_err(|_|"Internal cubemap face count error".into())
}

pub fn direction_to_face_uv(d:[f32;3])->(usize,f32,f32){
 let ax=d[0].abs();let ay=d[1].abs();let az=d[2].abs();
 if ax>=ay&&ax>=az {if d[0]>=0.0{(0,-d[2]/ax,-d[1]/ax)}else{(1,d[2]/ax,-d[1]/ax)}}
 else if ay>=ax&&ay>=az {if d[1]>=0.0{(2,d[0]/ay,d[2]/ay)}else{(3,d[0]/ay,-d[2]/ay)}}
 else if d[2]>=0.0{(4,d[0]/az,-d[1]/az)}else{(5,-d[0]/az,-d[1]/az)}
}
pub(crate) fn sample_float_face(face:&image::Rgb32FImage,s:f32,t:f32)->image::Rgb<f32>{
 let w=face.width() as f32;let h=face.height() as f32;let x=((s+1.0)*0.5*w-0.5).clamp(0.0,w-1.0);let y=((t+1.0)*0.5*h-0.5).clamp(0.0,h-1.0);
 let x0=x.floor() as u32;let y0=y.floor() as u32;let x1=(x0+1).min(face.width()-1);let y1=(y0+1).min(face.height()-1);let tx=x-x0 as f32;let ty=y-y0 as f32;
 let a=face.get_pixel(x0,y0);let b=face.get_pixel(x1,y0);let c=face.get_pixel(x0,y1);let d=face.get_pixel(x1,y1);let mut o=[0.0;3];
 for k in 0..3{let top=a[k]*(1.0-tx)+b[k]*tx;let bottom=c[k]*(1.0-tx)+d[k]*tx;o[k]=top*(1.0-ty)+bottom*ty;}image::Rgb(o)
}
pub fn cubemap_to_equirectangular(faces:&[DynamicImage],width:u32,height:u32)->Result<DynamicImage,String>{
 if faces.len()!=6{return Err("Exactly six cubemap faces are required in +X, -X, +Y, -Y, +Z, -Z order.".into());}
 if width==0||height==0||width!=height.saturating_mul(2){return Err("Output dimensions must be non-zero and 2:1.".into());}
 let size=faces[0].width();if size==0||faces[0].height()!=size||faces.iter().any(|f|f.width()!=size||f.height()!=size){return Err("All cubemap faces must have identical square dimensions.".into());}
 let src:Vec<image::Rgb32FImage>=faces.iter().map(DynamicImage::to_rgb32f).collect();let mut out=image::Rgb32FImage::new(width,height);
 for y in 0..height{for x in 0..width{let lon=((x as f32+0.5)/width as f32-0.5)*2.0*std::f32::consts::PI;let lat=(0.5-(y as f32+0.5)/height as f32)*std::f32::consts::PI;let d=[lat.cos()*lon.cos(),lat.sin(),lat.cos()*lon.sin()];let(f,s,t)=direction_to_face_uv(d);out.put_pixel(x,y,sample_float_face(&src[f],s,t));}}
 Ok(DynamicImage::ImageRgb32F(out))
}

#[cfg(test)]
mod extended_projection_tests {
    use super::*;
    #[test]
    fn direction_face_mapping_round_trips_centres() {
        for (index, face) in CubeFace::ALL.iter().enumerate() {
            let direction=face_direction(*face,0.0,0.0);
            let (mapped, s, t)=direction_to_face_uv(direction);
            assert_eq!(mapped,index);
            assert!(s.abs()<1e-6 && t.abs()<1e-6);
        }
    }
    #[test]
    fn hdr_values_above_one_survive_both_projection_directions() {
        let source=image::Rgb32FImage::from_pixel(64,32,image::Rgb([4.0,2.0,1.5]));
        let pano=DynamicImage::ImageRgb32F(source);
        let cube=equirectangular_to_cubemap_float(&pano,16).unwrap();
        assert!(cube.iter().any(|(_,face)|face.pixels().any(|p|p[0]>1.0)));
        let faces:Vec<DynamicImage>=cube.into_iter().map(|(_,face)|DynamicImage::ImageRgb32F(face)).collect();
        let restored=cubemap_to_equirectangular(&faces,64,32).unwrap().to_rgb32f();
        assert!(restored.pixels().any(|p|p[0]>1.0));
        assert!((restored.get_pixel(32,16)[0]-4.0).abs()<0.1);
    }
    #[test]
    fn reverse_projection_rejects_mismatched_faces() {
        let faces=vec![DynamicImage::ImageRgb8(image::RgbImage::new(16,16));6];
        assert!(cubemap_to_equirectangular(&faces,64,32).is_ok());
        let mut bad=faces;bad[5]=DynamicImage::ImageRgb8(image::RgbImage::new(8,8));
        assert!(cubemap_to_equirectangular(&bad,64,32).is_err());
    }
}

#[cfg(test)]
mod cubemap_orientation_tests {
 use super::*;
 #[test]
 fn reverse_projection_keeps_cardinal_face_orientation(){
  let colors=[[255,0,0],[0,255,0],[0,0,255],[255,255,0],[0,255,255],[255,0,255]];
  let faces:Vec<DynamicImage>=colors.iter().map(|c|DynamicImage::ImageRgb8(image::RgbImage::from_pixel(8,8,image::Rgb(*c)))).collect();
  let pano=cubemap_to_equirectangular(&faces,64,32).unwrap().to_rgb8();
  assert!(pano.get_pixel(32,16)[0]>200,"longitude 0 should sample +X");
  assert!(pano.get_pixel(48,16)[2]>200,"longitude +90 should sample +Z");
  assert!(pano.get_pixel(0,16)[1]>200,"longitude -180 should sample -X");
  assert!(pano.get_pixel(16,16)[0]>200,"longitude -90 should sample -Z");
 }
}
