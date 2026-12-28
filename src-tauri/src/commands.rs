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
pub async fn read_image_preview(path: String, max_dimension: Option<u32>) -> Result<Vec<u8>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let image = image::open(&path).map_err(|e| e.to_string())?;
        let limit = max_dimension.unwrap_or(2048).clamp(128, 4096);
        let preview = image.thumbnail(limit, limit);
        let mut cursor = Cursor::new(Vec::new());
        preview.write_to(&mut cursor, image::ImageFormat::Png).map_err(|e| e.to_string())?;
        Ok::<_, String>(cursor.into_inner())
    }).await.map_err(|e| e.to_string())?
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
pub async fn validate_skybox(path:String)->Result<crate::validator::ValidationReport,String>{
 tauri::async_runtime::spawn_blocking(move||{let reader=image::ImageReader::open(&path).map_err(|e|e.to_string())?.with_guessed_format().map_err(|e|e.to_string())?;let format=reader.format().map(|f|format!("{f:?}")).unwrap_or_else(||"Unknown".into());let image=reader.decode().map_err(|e|e.to_string())?;Ok::<_,String>(crate::validator::validate(path,image.width(),image.height(),format,format!("{:?}",image.color())))}).await.map_err(|e|e.to_string())?
}
