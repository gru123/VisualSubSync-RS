use rquickjs::{CatchResultExt, Context, Function, Runtime};
use serde_json::Value;
use std::time::{Duration, Instant};

pub fn run(
    input: &str,
    source: &str,
    request: &Value,
    measure: fn(String) -> usize,
) -> Result<Value, String> {
    let rt = Runtime::new().map_err(|e| e.to_string())?;
    rt.set_memory_limit(96 * 1024 * 1024);
    rt.set_max_stack_size(512 * 1024);
    let deadline = Instant::now() + Duration::from_secs(3);
    rt.set_interrupt_handler(Some(Box::new(move || Instant::now() >= deadline)));
    let context = Context::full(&rt).map_err(|e| e.to_string())?;
    context.with(|ctx| {
        let execute = || -> rquickjs::Result<String> {
            let g = ctx.globals();
            g.set("input", input)?;
            g.set("measure", Function::new(ctx.clone(), measure)?)?;
            ctx.eval::<(), _>(include_str!("plugin_api.js"))?;
            let mut opts = rquickjs::context::EvalOptions::default();
            opts.strict = false;
            ctx.eval_with_options::<(), _>(source, opts)?;
            let f: Function = g.get("execute")?;
            f.call((ctx.json_parse(request.to_string())?,))
        };
        let result = execute().catch(&ctx).map_err(|e| e.to_string())?;
        serde_json::from_str(&result).map_err(|e| e.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample() -> Value {
        json!({
            "rows":[[100,200,"a","Adam","Default"],[150,550,"Hello!","",""],[555,655,"What?","",""]],
            "refs":[[[120,400,"Test","",""]],[[125,450,"B","",""]]],"selected":[0,2],
            "offsets":[80,80,500],"visible":true,"cuts":[200,800],"params":{},
            "video":{"Fps":25},"rules":{"MinimumDuration":1000,"MaximumDuration":6000,"MinimumBlank":80,
            "CpsTarget":17,"RsTargetIndex":3,"RsTargetX100":2000},"language":"pl","cursor":300,"libs":{}
        })
    }

    #[test]
    fn manual_examples_run_in_quickjs() {
        let mut input = sample();
        input["video"]["AudioTracks"] = json!([{"Label":"English"}]);
        input["video"]["AudioTrack"] = json!(1);
        for manual in [
            include_str!("../jsplugin/API.pl.txt"),
            include_str!("../jsplugin/API.en.txt"),
        ] {
            let text = manual.replace("\r\n", "\n");
            let mut count = 0;
            for code in text.split("\n\n").filter(|s| s.starts_with("var ")) {
                let action = code.starts_with("var LogActor");
                let request = if action {
                    json!({"action":"LogActor"})
                } else {
                    json!({})
                };
                let result = run(&input.to_string(), code, &request, |_| 0).unwrap();
                if action {
                    assert_eq!(result["logs"], json!(["Adam"]));
                } else if code.starts_with("var VSSPlugin") {
                    assert_eq!(result["hits"].as_array().unwrap().len(), 3);
                } else {
                    assert!(!result["logs"].as_array().unwrap().is_empty(), "{code}");
                }
                count += 1;
            }
            assert_eq!(count, 8);
        }
    }

    #[test]
    fn baguette_scripts() {
        let mut input = sample();
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("jsplugin");
        let mut counts = [0; 3];
        let mut registered = std::collections::BTreeSet::new();
        for (index, folder) in ["common", "", "general"].into_iter().enumerate() {
            for file in std::fs::read_dir(root.join(folder)).unwrap() {
                let path = file.unwrap().path();
                if path.extension().is_none_or(|x| x != "js") {
                    continue;
                }
                counts[index] += 1;
                let src = std::fs::read_to_string(&path).unwrap();
                if index == 0 {
                    input["libs"][path.file_name().unwrap().to_str().unwrap()] = json!(src);
                    continue;
                }
                let invoke = |req| {
                    run(&input.to_string(), &src, &req, |s| s.len() * 12)
                        .unwrap_or_else(|e| panic!("{path:?}: {e}"))
                };
                let metadata = invoke(json!({"metadata":true}));
                if index == 1 {
                    assert!(metadata["name"].is_string(), "{path:?}");
                    assert!(metadata["color"].is_number(), "{path:?}");
                    assert!(
                        !metadata["description"].as_str().unwrap_or("").is_empty(),
                        "{path:?}"
                    );
                }
                let result = invoke(json!({}));
                assert_eq!(result["changes"], json!([]));
                for a in result["actions"].as_array().unwrap() {
                    registered.insert(a["id"].as_str().unwrap().to_owned());
                    invoke(json!({"action":a["id"]}));
                }
                for h in result["hits"].as_array().unwrap() {
                    if h["fix"] == true {
                        invoke(json!({"fix":h["i"]}));
                    }
                }
            }
        }
        assert_eq!(counts, [4, 27, 9]);
        for (id, _, _) in crate::keys::ACTIONS {
            if id.starts_with("JSAction_") {
                assert!(registered.contains(id), "missing {id}");
            }
        }
    }
    #[test]
    fn indices_cuts_and_extensions() {
        let src = r#"VSSPlugin={Name:"Test",HasError(s,prev,next){
            if (s.Index!==1) return "";
            if (s!==VSSCore.GetSubAt(0) || prev!==null || next.Index!==2 ||
                VSSCore.GetNextSelected(s).Index!==3 || s.Actor!=="Adam" ||
                SceneChange.GetPrevious(200)!==200 || SceneChange.GetNext(200)!==200 ||
                !SceneChange.Contains(200,200) || SceneChange.GetNext(801)!==-1 ||
                VSSRS.FrameToMs(3)!==120 || VSSRS.MsToFrame(120)!==3 ||
                VSSRS.GetVO2At(0).Text!=="B") throw Error("API");
            return "bad";
        },FixError(s){s.text="ok";}};"#;
        let input = sample().to_string();
        let check = run(&input, src, &json!({}), |_| 0).unwrap();
        assert_eq!(check["hits"][0]["i"], 0);
        let fix = run(&input, src, &json!({"fix":0}), |_| 0).unwrap();
        assert_eq!(fix["changes"], json!([[0, 100, 200, "ok"]]));
    }
    #[test]
    fn delivery_indices_and_group_fixes() {
        let mut data = sample();
        data["deliveryRows"] = json!([0, 2]);
        data["active"] = json!(2);
        data["rules"]["NF"] = json!([1, 2, 3]);
        let src = r#"var VSSPlugin = {Name:"Scope", HasError(s,p,n) {
            if (VSSCore.GetSubCount()!==2 || VSSRS.ActiveIndex!==1 ||
                VSSCore.NF[1]!==3 || VSSCore.GetNextSelected(VSSCore.GetFirst()).Text!=="What?") throw Error("scope");
            return p ? p.Text : n.Text;
        },FixError(s) { s.Text="fixed"; s.Actor="actor"; VSSCore.DeleteSubtitle(s.Index); }};"#;
        let input = data.to_string();
        let report = run(&input, src, &json!({}), |_| 0).unwrap();
        assert_eq!(report["hits"][1]["i"], 2);
        assert_eq!(report["hits"][0]["label"], "Scope · What?");
        let result = run(&input, src, &json!({"fixes":[1,2]}), |_| 0).unwrap();
        assert_eq!(result["changes"], json!([[2, 555, 655, "fixed"]]));
        assert_eq!(result["actors"], json!([[2, "actor"]]));
        assert_eq!(result["deleted"], json!([2]));
    }
    #[test]
    fn netflix_report_and_fixes() {
        let mut input = sample();
        input["rows"] = json!([
            [0, 1000, "a", "", ""],
            [1250, 2083, "b", "", ""],
            [4000, 4500, "c", "", ""]
        ]);
        input["rules"]["NF"] = json!([
            {"gap":true,"stop":1167},
            {"startCut":true,"stop":null},
            {"short":true,"longest":45,"cps":19,"lines":3}
        ]);
        input["rules"]["LineLimit"] = json!(42);
        input["rules"]["MinimumDuration"] = json!(833);
        let run_nf = |data: &Value, request| {
            run(
                &data.to_string(),
                include_str!("netflix.js"),
                &request,
                |_| 0,
            )
            .unwrap()
        };
        let report = run_nf(&input, json!({}));
        let hits = &report["hits"];
        assert_eq!(hits[0]["fix"], true);
        assert_eq!(hits[1]["fix"], false);
        let mut filtered = input.clone();
        filtered["rules"]["NF"][1] = json!({"skip":true});
        let view = run_nf(&filtered, json!({}));
        assert_eq!(view["hits"].as_array().unwrap().len(), 2);
        assert_eq!(view["hits"][1]["i"], 2);
        assert_eq!(hits[2]["fix"], false);
        let label = hits[2]["label"].as_str().unwrap();
        for part in ["833 ms", "CPS > 17", "Line > 42", "two lines"] {
            assert!(label.contains(part), "{label}");
        }
        let fixes = json!({"fixes":[0,1,2]});
        assert_eq!(
            run_nf(&input, fixes.clone())["changes"],
            json!([[0, 0, 1167, "a"]])
        );
        input["locked"] = json!(true);
        assert_eq!(run_nf(&input, fixes)["changes"], json!([]));
        assert_eq!(run_nf(&input, json!({}))["hits"][0]["fix"], false);
    }

    #[test]
    fn metadata_and_group_fixes() {
        let src = r#"VSSPlugin={Name:"Group", Color:0x101010, Description:"example",
            ParamSuffix:{Value:"?",Unit:"text",Description:"extra"},
            HasError:s=>s.Text?"bad":"",
            FixError(s){s.Text+=this.ParamSuffix.Value}
        }"#;
        let mut input = sample();
        input["colors"] = json!({"Group":123});
        input["params"] = json!({"Group":{"ParamSuffix":"!"}});
        let run = |request| super::run(&input.to_string(), src, &request, |_| 0).unwrap();
        let meta = run(json!({"metadata":true}));
        assert_eq!(meta["color"], 123);
        assert_eq!(
            meta["params"][0],
            json!(["ParamSuffix", "!", "text", "extra"])
        );
        let out = run(json!({"fixes":[0,2]}));
        assert_eq!(
            out["changes"],
            json!([[0, 100, 200, "a!"], [2, 555, 655, "What?!"]])
        );
    }
    #[test]
    fn editor_syntax_location() {
        let error = run(
            &sample().to_string(),
            "// example\nvar x=;",
            &json!({}),
            |_| 0,
        )
        .unwrap_err();
        assert!(error.contains("eval_script:2:"), "{error}");
    }

    #[test]
    fn stops_infinite_script() {
        assert!(run(&sample().to_string(), "while(true){}", &json!({}), |_| 0).is_err());
    }
}
