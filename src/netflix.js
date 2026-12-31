// Netflix Subtitle Timing Guidelines. Frame decisions and safe edit targets
// come from the same evaluator as the waveform and the subtitle grid.
var VSSPlugin = {
    Name: "Netflix",
    Description: "Subtitle timing, reading speed and line length",
    Color: 0xe50914,
    HasError(sub) {
        const rule = VSSCore.NF[sub.Index - 1];
        if (rule.skip) return "";
        const issues = [];
        if (rule.short) issues.push("Duration < " + VSSCore.MinimumDuration + " ms");
        if (VSSCore.MaximumDuration && sub.DurationMs > VSSCore.MaximumDuration)
            issues.push("Duration > " + VSSCore.MaximumDuration + " ms");
        if (rule.gap) issues.push("Gap: expected 2 frames or at least half a second");
        if (rule.startCut) issues.push("Review start near shot change");
        if (rule.endCut) issues.push("Review end near shot change");
        if (VSSCore.CpsTarget && rule.cps > VSSCore.CpsTarget)
            issues.push("CPS > " + VSSCore.CpsTarget);
        if (VSSCore.LineLimit && rule.longest > VSSCore.LineLimit)
            issues.push("Line > " + VSSCore.LineLimit);
        if (rule.lines > 2) issues.push("More than two lines");
        if (rule.ellipsis) issues.push("Use … instead of ...");
        if (rule.dual) issues.push("Review dual-speaker hyphens and spacing");
        return issues.join(" • ");
    },
    CanFixError(sub) {
        return !VSSRS.EditLocked && VSSCore.NF[sub.Index - 1].stop != null;
    },
    FixError(sub) {
        if (this.CanFixError(sub)) sub.Stop = VSSCore.NF[sub.Index - 1].stop;
    }
};
