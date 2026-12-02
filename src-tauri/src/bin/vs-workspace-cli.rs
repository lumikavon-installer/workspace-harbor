use serde_json::{json, Value};
use std::{env, process};
use workspace_harbor_lib::agent;

fn main() {
    let mut args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        help();
        return;
    }
    let command = args.remove(0);
    let result = match command.as_str() {
        "help" | "--help" | "-h" => {
            help();
            return;
        }
        "version" | "--version" | "-V" => {
            println!("vs-workspace-cli {}", env!("CARGO_PKG_VERSION"));
            return;
        }
        "ping" => agent::call("ping", Value::Null).map(|data| print_json(&data)),
        "list" => list(&args),
        "groups" => collection("groups", &args),
        "tags" => collection("tags", &args),
        "open" => action("open", "workspace", &args),
        "terminal" => action("terminal", "workspace", &args),
        "create" => create(&args),
        "update" => update(&args),
        "delete" => delete(&args),
        "favorite" => favorite(&args),
        "status" => status(&args),
        other => Err(workspace_harbor_lib::AppError::new(
            "invalid_args",
            format!("Unknown command “{other}”. Run vs-workspace-cli help."),
        )),
    };
    if let Err(error) = result {
        eprintln!("error [{}]: {}", error.code, error.detail);
        process::exit(1);
    }
}

fn help() {
    println!(
        "vs-workspace-cli {} — operate Workspace Harbor through its local socket\n\
         \n\
         Usage:\n\
           vs-workspace-cli ping\n\
           vs-workspace-cli list [--query TEXT] [--json]\n\
           vs-workspace-cli groups [--json]\n\
           vs-workspace-cli tags [--json]\n\
           vs-workspace-cli open <id|name|target>\n\
           vs-workspace-cli terminal <id|name|target>\n\
           vs-workspace-cli create --name NAME --target TARGET [--group GROUP] [--tags A,B] [--notes TEXT] [--status STATUS] [--favorite]\n\
           vs-workspace-cli update <id|name|target> [--name NAME] [--target TARGET] [--group GROUP|none] [--tags A,B] [--notes TEXT] [--status STATUS] [--favorite|--no-favorite]\n\
           vs-workspace-cli delete <id|name|target> --yes\n\
           vs-workspace-cli favorite <id|name|target> [--off]\n\
           vs-workspace-cli status <id|name|target> <development|maintenance|archived>\n\
         \n\
         The app must be running. Status values: development, maintenance, archived.\n\
         The socket and token live under ~/.config/workspace-harbor/.",
        env!("CARGO_PKG_VERSION")
    );
}

fn flag(args: &[String], name: &str) -> bool {
    args.iter().any(|arg| arg == name)
}

fn option(args: &[String], name: &str) -> Option<String> {
    args.iter()
        .position(|arg| arg == name)
        .and_then(|index| args.get(index + 1))
        .cloned()
}

fn positional(args: &[String]) -> Option<&String> {
    args.iter().find(|arg| !arg.starts_with("--"))
}

fn required(args: &[String], name: &str) -> Result<String, workspace_harbor_lib::AppError> {
    option(args, name).ok_or_else(|| {
        workspace_harbor_lib::AppError::new("invalid_args", format!("{name} is required"))
    })
}

fn query_arg(args: &[String]) -> Result<String, workspace_harbor_lib::AppError> {
    positional(args).cloned().ok_or_else(|| {
        workspace_harbor_lib::AppError::new("invalid_args", "A workspace query is required")
    })
}

fn print_json(value: &Value) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
    );
}

fn list(args: &[String]) -> Result<(), workspace_harbor_lib::AppError> {
    let mut payload = json!({ "limit": 300 });
    if let Some(query) = option(args, "--query") {
        payload["query"] = json!(query);
    }
    let data = agent::call("list", payload)?;
    if flag(args, "--json") {
        print_json(&data);
        return Ok(());
    }
    let workspaces = data["workspaces"].as_array().cloned().unwrap_or_default();
    println!(
        "{} groups, {} tags, {} workspaces",
        data["groups"].as_array().map(Vec::len).unwrap_or(0),
        data["tags"].as_array().map(Vec::len).unwrap_or(0),
        workspaces.len()
    );
    for workspace in workspaces {
        let name = workspace["name"].as_str().unwrap_or("?");
        let status = workspace["status"].as_str().unwrap_or("?");
        let count = workspace["openCount"].as_u64().unwrap_or(0);
        let target = workspace["target"].as_str().unwrap_or("");
        let marker = if workspace["favorite"].as_bool().unwrap_or(false) {
            "*"
        } else {
            " "
        };
        println!("{marker} {name}  [{status}]  opens={count}\n    {target}");
    }
    Ok(())
}

fn collection(name: &str, args: &[String]) -> Result<(), workspace_harbor_lib::AppError> {
    let data = agent::call(name, Value::Null)?;
    if flag(args, "--json") {
        print_json(&data);
        return Ok(());
    }
    let items = data.as_array().cloned().unwrap_or_default();
    for item in items {
        match name {
            "groups" => println!(
                "{}  {}  parent={}",
                item["id"].as_str().unwrap_or(""),
                item["path"].as_str().unwrap_or(""),
                item["parentId"].as_str().unwrap_or("-")
            ),
            _ => println!(
                "{}  {}  {}",
                item["id"].as_str().unwrap_or(""),
                item["name"].as_str().unwrap_or(""),
                item["color"].as_str().unwrap_or("")
            ),
        }
    }
    Ok(())
}

fn action(command: &str, key: &str, args: &[String]) -> Result<(), workspace_harbor_lib::AppError> {
    let query = query_arg(args)?;
    let data = agent::call(command, json!({ key: query }))?;
    if command == "open" {
        println!(
            "Opened “{}” ({})",
            data["workspace"].as_str().unwrap_or("?"),
            data["outcome"].as_str().unwrap_or("?")
        );
    } else {
        println!(
            "Opened terminal for “{}”",
            data["workspace"].as_str().unwrap_or("?")
        );
    }
    Ok(())
}

fn create(args: &[String]) -> Result<(), workspace_harbor_lib::AppError> {
    let mut payload = json!({
        "name": required(args, "--name")?,
        "target": required(args, "--target")?,
    });
    if let Some(group) = option(args, "--group") {
        payload["group"] = json!(group);
    }
    if let Some(tags) = option(args, "--tags") {
        payload["tags"] = json!(tags);
    }
    if let Some(notes) = option(args, "--notes") {
        payload["notes"] = json!(notes);
    }
    if let Some(status) = option(args, "--status") {
        payload["status"] = json!(status);
    }
    if flag(args, "--favorite") {
        payload["favorite"] = json!(true);
    }
    let data = agent::call("create", payload)?;
    print_workspace(&data["workspace"]);
    Ok(())
}

fn update(args: &[String]) -> Result<(), workspace_harbor_lib::AppError> {
    let query = query_arg(args)?;
    let mut payload = json!({ "workspace": query });
    let mut changed = false;
    for name in ["--name", "--target", "--notes", "--status"] {
        if let Some(value) = option(args, name) {
            payload[&name[2..]] = json!(value);
            changed = true;
        }
    }
    if let Some(group) = option(args, "--group") {
        payload["group"] = json!(group);
        changed = true;
    }
    if let Some(tags) = option(args, "--tags") {
        payload["tags"] = json!(tags);
        changed = true;
    }
    if flag(args, "--favorite") {
        payload["favorite"] = json!(true);
        changed = true;
    }
    if flag(args, "--no-favorite") {
        payload["favorite"] = json!(false);
        changed = true;
    }
    if !changed {
        return Err(workspace_harbor_lib::AppError::new(
            "invalid_args",
            "Provide at least one field to update",
        ));
    }
    let data = agent::call("update", payload)?;
    print_workspace(&data["workspace"]);
    Ok(())
}

fn delete(args: &[String]) -> Result<(), workspace_harbor_lib::AppError> {
    if !flag(args, "--yes") {
        return Err(workspace_harbor_lib::AppError::new(
            "confirmation_required",
            "Pass --yes to confirm deletion. Files on disk are never deleted.",
        ));
    }
    let query = query_arg(args)?;
    let data = agent::call("delete", json!({ "workspace": query }))?;
    let deleted = data["deleted"].as_array().cloned().unwrap_or_default();
    println!(
        "Deleted {}",
        deleted
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join(", ")
    );
    Ok(())
}

fn favorite(args: &[String]) -> Result<(), workspace_harbor_lib::AppError> {
    let query = query_arg(args)?;
    let value = !flag(args, "--off");
    let data = agent::call("favorite", json!({ "workspace": query, "value": value }))?;
    print_workspace(&data["workspace"]);
    Ok(())
}

fn status(args: &[String]) -> Result<(), workspace_harbor_lib::AppError> {
    let query = query_arg(args)?;
    let status = args
        .iter()
        .find(|arg| matches!(arg.as_str(), "development" | "maintenance" | "archived"))
        .cloned()
        .ok_or_else(|| {
            workspace_harbor_lib::AppError::new(
                "invalid_args",
                "Status must be development, maintenance or archived",
            )
        })?;
    let data = agent::call("status", json!({ "workspace": query, "status": status }))?;
    print_workspace(&data["workspace"]);
    Ok(())
}

fn print_workspace(value: &Value) {
    if value.is_object() {
        println!(
            "{}  [{}]  {}",
            value["name"].as_str().unwrap_or("?"),
            value["status"].as_str().unwrap_or("?"),
            value["target"].as_str().unwrap_or("")
        );
    } else {
        print_json(value);
    }
}
