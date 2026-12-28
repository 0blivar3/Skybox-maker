use image::{DynamicImage, Rgba, RgbaImage};
fn smoothstep(x: f32) -> f32 { let t=x.clamp(0.0,1.0); t*t*(3.0-2.0*t) }
pub fn correct_rgba8(image: &mut RgbaImage, width: u32) -> Result<(),String> {
 let (w,h)=image.dimensions();
 if w<4 || h==0 || width==0 || width>w/8 { return Err("Correction width must be between 1 and one eighth of the image width".into()); }
 for y in 0..h { for i in 0..width {
  let lx=i; let rx=w-1-i; let a=*image.get_pixel(lx,y); let b=*image.get_pixel(rx,y);
  let k=1.0-smoothstep(i as f32/width as f32); let mut left=[0u8;4]; let mut right=[0u8;4];
  for c in 0..4 { let mean=(a[c] as f32+b[c] as f32)*0.5; left[c]=(a[c] as f32*(1.0-k)+mean*k).round() as u8; right[c]=(b[c] as f32*(1.0-k)+mean*k).round() as u8; }
  image.put_pixel(lx,y,Rgba(left)); image.put_pixel(rx,y,Rgba(right));
 }}
 Ok(())
}
pub fn correct_float_rgb(image: &mut image::Rgb32FImage, width:u32)->Result<(),String>{
 let (w,h)=image.dimensions();
 if w<4 || h==0 || width==0 || width>w/8 { return Err("Correction width must be between 1 and one eighth of the image width".into()); }
 for y in 0..h { for i in 0..width {
  let lx=i; let rx=w-1-i; let a=*image.get_pixel(lx,y); let b=*image.get_pixel(rx,y); let k=1.0-smoothstep(i as f32/width as f32);
  let mut l=[0.0;3]; let mut r=[0.0;3]; for c in 0..3 { let m=(a[c]+b[c])*0.5; l[c]=a[c]*(1.0-k)+m*k; r[c]=b[c]*(1.0-k)+m*k; }
  image.put_pixel(lx,y,image::Rgb(l)); image.put_pixel(rx,y,image::Rgb(r));
 }}
 Ok(())
}
pub fn correct_dynamic(source:DynamicImage,width:u32)->Result<DynamicImage,String>{
 match source {
  DynamicImage::ImageRgb32F(mut v)=>{correct_float_rgb(&mut v,width)?;Ok(DynamicImage::ImageRgb32F(v))}
  DynamicImage::ImageRgba32F(v)=>{let mut rgb=DynamicImage::ImageRgba32F(v).to_rgb32f();correct_float_rgb(&mut rgb,width)?;Ok(DynamicImage::ImageRgb32F(rgb))}
  other=>{let mut rgba=other.to_rgba8();correct_rgba8(&mut rgba,width)?;Ok(DynamicImage::ImageRgba8(rgba))}
 }
}
#[cfg(test)] mod tests { use super::*; #[test] fn edges_converge(){let mut i=RgbaImage::from_fn(32,2,|x,_|if x<16{Rgba([0,0,0,255])}else{Rgba([200,200,200,255])});correct_rgba8(&mut i,4).unwrap();assert_eq!(i.get_pixel(0,0),i.get_pixel(31,0));} #[test] fn rejects_wide_band(){let mut i=RgbaImage::new(16,8);assert!(correct_rgba8(&mut i,3).is_err());} }
pub fn correct_cubemap(images:Vec<DynamicImage>,band:u32)->Result<Vec<image::Rgb32FImage>,String>{
 if images.len()!=6{return Err("Exactly six cubemap faces are required.".into());}let size=images[0].width();
 if size<8||images.iter().any(|i|i.width()!=size||i.height()!=size){return Err("Cubemap faces must be identical square images of at least 8px.".into());}
 if band==0||band>size/8{return Err("Correction width must be 1 to one eighth of the face size.".into());}
 let src:Vec<image::Rgb32FImage>=images.iter().map(DynamicImage::to_rgb32f).collect();let mut out=src.clone();
 let smooth=|v:f32|{let t=v.clamp(0.0,1.0);t*t*(3.0-2.0*t)};
 for face in 0..6{for y in 0..size{for x in 0..size{
  let dx=x.min(size-1-x);let dy=y.min(size-1-y);let(dist,edge)=if dx<=dy{(dx,if x<size/2{0}else{1})}else{(dy,if y<size/2{2}else{3})};if dist>=band{continue;}
  let mut s=2.0*(x as f32+0.5)/size as f32-1.0;let mut t=2.0*(y as f32+0.5)/size as f32-1.0;let ext=2.0*(dist+1) as f32/size as f32;
  match edge{0=>s=-1.0-ext,1=>s=1.0+ext,2=>t=-1.0-ext,_=>t=1.0+ext}
  let d=crate::projection::face_direction(crate::projection::CubeFace::ALL[face],s,t);let(n,ns,nt)=crate::projection::direction_to_face_uv(d);if n==face{continue;}
  let adjacent=crate::projection::sample_float_face(&src[n],ns,nt);let current=*src[face].get_pixel(x,y);let k=1.0-smooth(dist as f32/band as f32);let mut p=[0.0;3];for c in 0..3{p[c]=current[c]*(1.0-k)+adjacent[c]*k;}out[face].put_pixel(x,y,image::Rgb(p));
 }}}
 Ok(out)
}

#[cfg(test)]
mod cubemap_tests {
 use super::*;
 #[test]
 fn uniform_faces_remain_uniform_after_seam_correction(){
  let images=(0..6).map(|_|DynamicImage::ImageRgb8(image::RgbImage::from_pixel(16,16,image::Rgb([128,64,32])))).collect();
  let corrected=correct_cubemap(images,2).unwrap();
  assert_eq!(corrected.len(),6);
  for face in corrected { for pixel in face.pixels(){assert!((pixel[0]-128.0/255.0).abs()<1e-5);} }
 }
 #[test]
 fn rejects_invalid_cubemap_band(){
  let images=(0..6).map(|_|DynamicImage::ImageRgb8(image::RgbImage::new(16,16))).collect();
  assert!(correct_cubemap(images,3).is_err());
 }
}
