use crate::error::AppError;
use serde::{Deserialize, Serialize};
use std::{fs, io::Cursor, path::{Path, PathBuf}};
use uuid::Uuid;
use crate::projection::equirectangular_to_cubemap;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageInfo {
    pub path: String,
    pub format: String,
    pub width: u32,
    pub height: u32,
    pub file_size: u64,
    pub has_alpha: bool,
    pub aspect_ratio: f64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SkyProject {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub assets: Vec<String>,
    pub active_asset: Option<String>,
}

#[tauri::command]
pub async fn inspect_image(path: String) -> Result<ImageInfo, String> {
    tauri::async_runtime::spawn_blocking(move || inspect_image_sync(&path))
        .await.map_err(|e| e.to_string())?
        .map_err(|e| e.to_string())
}

fn inspect_image_sync(path: &str) -> Result<ImageInfo, AppError> {
    let image = image::ImageReader::open(path)?.with_guessed_format()?.decode()?;
    let (width, height) = (image.width(), image.height());
    let format = image::ImageReader::open(path)?.with_guessed_format()?.format()
        .map(|f| format!("{f:?}")).unwrap_or_else(|| "Unknown".into());
    let file_size = fs::metadata(path)?.len();
    let has_alpha = image.color().has_alpha();
    Ok(ImageInfo {
        path: path.into(), format, width, height, file_size, has_alpha,
        aspect_ratio: width as f64 / height.max(1) as f64,
    })
}


#[tauri::command]
pub async fn read_image_preview(path:String,max_dimension:Option<u32>,exposure_ev:Option<f32>,tone_mapping:Option<String>)->Result<Vec<u8>,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let src=image::open(&path).map_err(|e|e.to_string())?;let ev=exposure_ev.unwrap_or(0.0).clamp(-16.0,16.0);let mapper=tone_mapping.unwrap_or_else(||"aces".into()).to_ascii_lowercase();
  let mapped=match src{
   image::DynamicImage::ImageRgb32F(data)=>{let mut out=image::RgbaImage::new(data.width(),data.height());for(x,y,p)in data.enumerate_pixels(){let mut q=[0u8;4];for c in 0..3{let v=(p[c].max(0.0)*2.0_f32.powf(ev)).max(0.0);let m=match mapper.as_str(){"reinhard"=>v/(1.0+v),"linear"=>v.clamp(0.0,1.0),_=>((v*(2.51*v+0.03))/(v*(2.43*v+0.59)+0.14)).clamp(0.0,1.0)};let s=if m<=0.0031308{m*12.92}else{1.055*m.powf(1.0/2.4)-0.055};q[c]=(s.clamp(0.0,1.0)*255.0).round() as u8;}q[3]=255;out.put_pixel(x,y,image::Rgba(q));}image::DynamicImage::ImageRgba8(out)}
   image::DynamicImage::ImageRgba32F(data)=>{let mut out=image::RgbaImage::new(data.width(),data.height());for(x,y,p)in data.enumerate_pixels(){let mut q=[0u8;4];for c in 0..3{let v=(p[c].max(0.0)*2.0_f32.powf(ev)).max(0.0);let m=match mapper.as_str(){"reinhard"=>v/(1.0+v),"linear"=>v.clamp(0.0,1.0),_=>((v*(2.51*v+0.03))/(v*(2.43*v+0.59)+0.14)).clamp(0.0,1.0)};let s=if m<=0.0031308{m*12.92}else{1.055*m.powf(1.0/2.4)-0.055};q[c]=(s.clamp(0.0,1.0)*255.0).round() as u8;}q[3]=(p[3].clamp(0.0,1.0)*255.0).round() as u8;out.put_pixel(x,y,image::Rgba(q));}image::DynamicImage::ImageRgba8(out)}
   other=>other
  };
  let preview=mapped.thumbnail(max_dimension.unwrap_or(2048).clamp(128,4096),max_dimension.unwrap_or(2048).clamp(128,4096));let mut cursor=Cursor::new(Vec::new());preview.write_to(&mut cursor,image::ImageFormat::Png).map_err(|e|e.to_string())?;Ok::<_,String>(cursor.into_inner())
 }).await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub async fn create_project(path: String, name: String) -> Result<SkyProject, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let project = SkyProject {
            schema_version: 1, id: Uuid::new_v4().to_string(), name,
            assets: Vec::new(), active_asset: None,
        };
        let target = PathBuf::from(path);
        if let Some(parent) = target.parent() { fs::create_dir_all(parent)?; }
        let temp = target.with_extension("skyproj.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(&project)?)?;
        fs::rename(temp, target)?;
        Ok::<_, AppError>(project)
    }).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn read_project(path: String) -> Result<SkyProject, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let content = fs::read_to_string(Path::new(&path))?;
        let project: SkyProject = serde_json::from_str(&content)?;
        if project.schema_version != 1 {
            return Err(AppError::InvalidProject(format!("Unsupported schema version: {}", project.schema_version)));
        }
        Ok::<_, AppError>(project)
    }).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}


#[tauri::command]
pub async fn save_project(path: String, project: SkyProject) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if project.schema_version != 1 {
            return Err(AppError::InvalidProject(format!("Unsupported schema version: {}", project.schema_version)));
        }
        if project.name.trim().is_empty() {
            return Err(AppError::InvalidProject("Project name cannot be empty".into()));
        }
        let target = PathBuf::from(path);
        if let Some(parent) = target.parent() { fs::create_dir_all(parent)?; }
        let temp = target.with_extension("skyproj.tmp");
        fs::write(&temp, serde_json::to_vec_pretty(&project)?)?;
        if target.exists() { fs::remove_file(&target)?; }
        fs::rename(temp, target)?;
        Ok::<_, AppError>(())
    }).await.map_err(|e| e.to_string())?.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_round_trip_json() {
        let project = SkyProject {
            schema_version: 1, id: "test-id".into(), name: "Test".into(),
            assets: vec!["sky.png".into()], active_asset: Some("sky.png".into()),
        };
        let encoded = serde_json::to_string(&project).unwrap();
        let decoded: SkyProject = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.name, "Test");
        assert_eq!(decoded.assets.len(), 1);
    }
}
#[tauri::command]
pub async fn convert_equirectangular_to_cubemap(input_path: String, output_dir: String, face_size: u32) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let panorama = image::open(&input_path).map_err(|e| e.to_string())?;
        if matches!(panorama.color(), image::ColorType::Rgb32F | image::ColorType::Rgba32F) {
            return Err("This cubemap export path is LDR-only; HDR-preserving conversion is not implemented yet.".into());
        }
        let faces = equirectangular_to_cubemap(&panorama, face_size)?;
        fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;
        let mut written = Vec::with_capacity(6);
        for (face, image) in faces {
            let path = PathBuf::from(&output_dir).join(format!("{}.png", face.suffix()));
            image.save(&path).map_err(|e| e.to_string())?;
            written.push(path.to_string_lossy().into_owned());
        }
        Ok::<_, String>(written)
    }).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn export_cubemap(input_path:String,output_dir:String,face_size:u32,format:String)->Result<Vec<String>,String>{
 tauri::async_runtime::spawn_blocking(move||{
  let panorama=image::open(&input_path).map_err(|e|e.to_string())?;let fmt=format.to_ascii_lowercase();
  if !matches!(fmt.as_str(),"png"|"exr"|"hdr"){return Err("Supported formats: PNG, EXR and HDR.".into());}
  fs::create_dir_all(&output_dir).map_err(|e|e.to_string())?;let mut written=Vec::new();
  if fmt=="png" {
   if matches!(panorama.color(),image::ColorType::Rgb32F|image::ColorType::Rgba32F){return Err("PNG is LDR and cannot preserve HDR values. Choose EXR or HDR.".into());}
   for(face,pixels)in equirectangular_to_cubemap(&panorama,face_size)?{let p=PathBuf::from(&output_dir).join(format!("{}.png",face.suffix()));pixels.save(&p).map_err(|e|e.to_string())?;written.push(p.to_string_lossy().into_owned());}
  }else{
   for(face,pixels)in crate::projection::equirectangular_to_cubemap_float(&panorama,face_size)?{let p=PathBuf::from(&output_dir).join(format!("{}.{}",face.suffix(),fmt));image::DynamicImage::ImageRgb32F(pixels).save(&p).map_err(|e|format!("Failed to write {}: {e}",p.display()))?;written.push(p.to_string_lossy().into_owned());}
  }Ok::<_,String>(written)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub async fn smart_correct_panorama(input_path:String,output_path:String,seam_width:u32)->Result<String,String>{
 tauri::async_runtime::spawn_blocking(move||{let src=image::open(&input_path).map_err(|e|e.to_string())?;let result=crate::smart_correction::correct_dynamic(src,seam_width)?;result.save(&output_path).map_err(|e|format!("Failed to save corrected image: {e}"))?;Ok::<_,String>(output_path)}).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub async fn validate_skybox(path:String,profile:String)->Result<crate::validator::ValidationReport,String>{
 tauri::async_runtime::spawn_blocking(move||{let reader=image::ImageReader::open(&path).map_err(|e|e.to_string())?.with_guessed_format().map_err(|e|e.to_string())?;let format=reader.format().map(|f|format!("{f:?}")).unwrap_or_else(||"Unknown".into());let image=reader.decode().map_err(|e|e.to_string())?;Ok::<_,String>(crate::validator::validate(path,image.width(),image.height(),format,format!("{:?}",image.color()),profile))}).await.map_err(|e|e.to_string())?
}

#[tauri::command]
pub async fn export_equirectangular(input_paths:Vec<String>,output_path:String,width:u32,height:u32,format:String)->Result<String,String>{
 tauri::async_runtime::spawn_blocking(move||{if input_paths.len()!=6{return Err("Select six faces in +X, -X, +Y, -Y, +Z, -Z order.".into());}
 let faces:Result<Vec<_>,_>=input_paths.iter().map(image::open).collect();let faces=faces.map_err(|e|e.to_string())?;let pano=crate::projection::cubemap_to_equirectangular(&faces,width,height)?;let fmt=format.to_ascii_lowercase();
 match fmt.as_str(){"exr"|"hdr"=>pano.save(&output_path).map_err(|e|e.to_string())?,"png"=>image::DynamicImage::ImageRgb8(pano.to_rgb8()).save(&output_path).map_err(|e|e.to_string())?,_=>return Err("Output format must be PNG, EXR or HDR.".into())}Ok::<_,String>(output_path)
 }).await.map_err(|e|e.to_string())?
}
#[tauri::command]
pub async fn smart_correct_cubemap(input_paths:Vec<String>,output_dir:String,seam_width:u32,format:String)->Result<Vec<String>,String>{
 tauri::async_runtime::spawn_blocking(move||{if input_paths.len()!=6{return Err("Select six faces in +X, -X, +Y, -Y, +Z, -Z order.".into());}
 let images:Result<Vec<_>,_>=input_paths.iter().map(image::open).collect();let images=images.map_err(|e|e.to_string())?;let faces=crate::smart_correction::correct_cubemap(images,seam_width)?;let fmt=format.to_ascii_lowercase();if !matches!(fmt.as_str(),"png"|"exr"|"hdr"){return Err("Use PNG, EXR or HDR output.".into());}
 fs::create_dir_all(&output_dir).map_err(|e|e.to_string())?;let mut paths=Vec::new();for(i,face)in faces.into_iter().enumerate(){let p=PathBuf::from(&output_dir).join(format!("{}.{}",["px","nx","py","ny","pz","nz"][i],fmt));let image=if fmt=="png"{image::DynamicImage::ImageRgb8(face.to_rgb8())}else{image::DynamicImage::ImageRgb32F(face)};image.save(&p).map_err(|e|e.to_string())?;paths.push(p.to_string_lossy().into_owned());}Ok::<_,String>(paths)
 }).await.map_err(|e|e.to_string())?
}
