// Each invocation runs inside a fresh QuickJS context.
const data = JSON.parse(input);
// Expose a dense track to plugins. Requests and results use master indices.
const deliveryRows = data.deliveryRows;
const masterIndex = i => deliveryRows ? deliveryRows[i] : i;
if (deliveryRows) {
    const local = new Map(deliveryRows.map((id,i) => [id,i]));
    data.rows = deliveryRows.map(id => data.rows[id]);
    if (data.rules.NF) data.rules.NF = deliveryRows.map(id => data.rules.NF[id]);
    data.selected = data.selected.filter(id => local.has(id)).map(id => local.get(id));
    data.active = local.get(data.active) ?? -1;
    if (data.active < 0) data.textRange = null;
}
const deleted = new Set();
const actions = [], logs = [], loaded = new Set();
function ScriptLog(message) { if (logs.length < 200) logs.push(String(message)); }
function LoadScript(path) {
    const key = path.replace(/^\.\.\//, "").replace(/^common\//, "");
    if (loaded.has(key)) return;
    if (!Object.prototype.hasOwnProperty.call(data.libs, key)) throw Error("Unknown library: " + path);
    loaded.add(key);
    (0, eval)(data.libs[key]);
}
function subtitle([Start, Stop, text, Actor, Style], i) {
    return {Index: i + 1, index: i + 1, Start, Stop, Text: text.replace(/\r?\n/g, "\r\n"), Actor, Style,
        get StrippedText() { return this.Text.replace(/\{[^}]*\}|<[^>]*>/g, ""); },
        get text() { return this.Text; }, set text(t) { this.Text=t; },
        get start() { return this.Start; }, set start(t) { this.Start=t; },
        get stop() { return this.Stop; }, set stop(t) { this.Stop=t; },
        get DurationMs() { return this.Stop - this.Start; }};
}
const rows = data.rows.map(subtitle), refs = data.refs.map(track => track.map(subtitle));
const cuts = data.cuts;
function bound(values, t, upper) {
    let a = 0, b = values.length;
    while (a < b) {
        const mid = (a+b) >>> 1;
        if (values[mid] < t || (upper && values[mid] === t)) a = mid+1;
        else b = mid;
    }
    return a;
}
var SceneChange = {
    Visible: data.visible, StartOffset: data.offsets[0], StopOffset: data.offsets[1],
    FilterOffset: data.offsets[2], GetCount: () => cuts.length,
    GetAt: i => cuts[i] ?? -1,
    GetNext: t => cuts[bound(cuts,t,false)] ?? -1,
    GetPrevious: t => cuts[bound(cuts,t,true)-1] ?? -1,
    Contains: (a,b) => cuts[bound(cuts,a,false)] <= b
};
var VSSRS = {
    Version: 1, SubtitleFormat: data.format, SupportsActors: data.actors,
    Speakers: (data.speakers || []).map(([Start,Stop,Id,Name]) => ({Start,Stop,Id,Name})),
    Video: data.video, SelectedIndices: data.selected.slice(),
    ActiveIndex: data.active, Selection: data.range, EditLocked: data.locked,
    GetVO2Count: () => refs[1].length, GetVO2At: i => refs[1][i] ?? null,
    FrameToMs: f => data.video.Fps ? Math.round(f*1000/data.video.Fps) : null,
    MsToFrame: t => data.video.Fps ? Math.round(t*data.video.Fps/1000) : null
};
var VSSCore = {
    ...data.rules, IsUnicode: true,
    DeleteSubtitle(index) {
        if (!Number.isInteger(index) || index < 1 || index > rows.length) return false;
        deleted.add(index - 1);
        return true;
    },
    GetSubCount: () => rows.length, GetSubAt: i => rows[i] ?? null,
    GetFirst: () => rows[0] ?? null, GetNext: s => rows[s.Index] ?? null,
    GetPrevious: s => rows[s.Index-2] ?? null,
    GetFirstSelected: () => rows[data.selected[0]] ?? null,
    GetNextSelected: s => rows[data.selected[bound(data.selected,s.Index,false)]] ?? null,
    GetVOCount: () => refs[0].length, GetVOAt: i => refs[0][i] ?? null,
    GetTextSelectionStart: () => data.textRange?.[0] ?? 0,
    GetTextSelectionLength: () => data.textRange?.[1] ?? 0,
    GetAudioCursorPosition: () => data.cursor,
    GetTargetLanguage: () => data.language,
    GetPluginParamValue: (name, key) => data.params[name]?.[key] ?? 0,
    MeasureStringWidth: (font,size,bold,text) => measure(String(text)),
    RegisterJavascriptAction: (id,label,shortcut) => actions.push({id,label,shortcut})
};
function execute(request) {
    const hits = [];
    const plugin = typeof VSSPlugin !== "undefined" ? VSSPlugin : {};
    const color = data.colors?.[plugin.Name] ?? plugin.Color ?? 0x659cd7;
    if (request.metadata) {
        const list = (key, pattern) => {
            const values = plugin[key];
            if (values === undefined) return [];
            if (!Array.isArray(values) || values.some(v => typeof v !== "string" || !pattern.test(v.trim())))
                throw Error(key + ": expected an array of " + (key === "ConflictsWith" ? "JS filenames" : "language codes"));
            return [...new Set(values.map(v => v.trim().toLowerCase()))];
        };
        const code = /^[a-z]{2,3}(?:[-_][a-z0-9]+)*$/i;
        const languages = list("Languages", code);
        const excluded = list("ExcludedLanguages", code);
        const conflicts = list("ConflictsWith", /^(?:(?:general|user)\/)?[^/\\]+\.js$/i);
        const params = Object.keys(plugin).filter(k => k.startsWith("Param") && plugin[k]?.Value != null)
            .map(k => [k, data.params[plugin.Name]?.[k] ?? plugin[k].Value, plugin[k].Unit || "", plugin[k].Description || ""]);
        return JSON.stringify({name:plugin.Name, description:plugin.Description || actions.map(a => a.label).join(" · "), color, params, languages, excluded, conflicts});
    }
    const fixing = request.fix != null || Array.isArray(request.fixes);
    const targets = new Set(request.fixes ?? [request.fix]);
    if (request.action) {
        if (!actions.some(a => a.id === request.action)) throw Error("Unknown action");
        globalThis[request.action].onExecute();
    } else if (typeof VSSPlugin !== "undefined") {
        const p = VSSPlugin;
        for (const [k,v] of Object.entries(data.params[p.Name] || {})) {
            if (k.startsWith("Param") && p[k]) p[k].Value = v;
        }
        for (let i=0; i<rows.length; ++i) {
            if (fixing && !targets.has(masterIndex(i))) continue;
            const args = [rows[i], rows[i-1] ?? null, rows[i+1] ?? null];
            const error = p.HasError(...args);
            if (!error) continue;
            if (fixing) p.FixError(...args);
            else hits.push({i:masterIndex(i), label: p.Name + " · " + (error === true ? p.Message : error),
                            fix: typeof p.FixError === "function" &&
                                 (typeof p.CanFixError !== "function" || !!p.CanFixError(...args))});
        }
    }
    const changes = [], actors = [];
    if (request.action || fixing) rows.forEach((s,i) => {
        const [start,stop,text] = data.rows[i], value = s.Text.replace(/\r\n/g,"\n");
        if (s.Actor !== data.rows[i][3]) actors.push([masterIndex(i),s.Actor]);
        if (start !== s.Start || stop !== s.Stop || value !== text)
            changes.push([masterIndex(i),Math.round(s.Start),Math.round(s.Stop),value]);
    });
    return JSON.stringify({color,hits, actions, changes, actors, logs, deleted: [...deleted].map(masterIndex)});
}

