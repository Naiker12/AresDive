use serde_json::{json, Value};

pub fn provider(name: &str) -> Result<&'static str, String> {
    match name {
        "Google Gemini" => Ok("gemini"),
        "OpenAI" => Ok("openai"),
        _ => Err("Elige Google Gemini u OpenAI y un modelo compatible con En vivo.".into()),
    }
}

pub fn start(config: &Value, text: &str, target: &Value, epoch: u64) -> Result<Value, String> {
    let name = provider(config["provider"].as_str().unwrap_or_default())?;
    Ok(json!({
        "type":"live_start","provider":name,"model":config["model"],
        "key":config["key"],"endpoint":config["endpoint"],"mode":"drive",
        "target":target,"frame_epoch":epoch,"user_intent":text,
        "consent_granted":true,"speak":false,"max_fps":1.0
    }))
}

#[test]
fn live_start_is_scoped_to_one_provider_and_target() {
    let config = json!({"provider":"Google Gemini","model":"fixture","key":"test","endpoint":"","fallback":{"key":"other"}});
    let target = json!({"device":"local-win","app":"test.exe","window":"1:2"});
    let request = start(&config, "describe", &target, 42).unwrap();
    assert_eq!(request["provider"], "gemini");
    assert_eq!(request["frame_epoch"], 42);
    assert_eq!(request["target"], target);
    assert_eq!(request["max_fps"], 1.0);
    assert!(request.get("fallback").is_none());
    assert!(provider("Ollama").is_err());
}
