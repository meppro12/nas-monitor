"use strict";
(function () {
const { esc, span, list, IC } = window.NM.kit;
window.NM.shell = function () {
    const NM = window.NM;
    const issues = NM.openIssues();
    const boxes = list(NM.data().containers);
    const sys = NM.data().system || {};
    const up = NM.connected();
    const small = document.documentElement.dataset.side === 'icons';
    const fails = issues.filter((i) => i.level === 'fail').length;
    const nav = (k, i, l, extra) => `<a class="nav ${NM.current === k ? 'on' : ''}" href="#" data-page="${k}" ${small ? `title="${l}" aria-label="${l}"` : ''}><svg viewBox="0 0 24 24">${IC[i]}</svg>${l}${extra || ''}</a>`;
    const issuesExtra = issues.length ? `<span class="cnt w">${issues.length}</span>` : '';
    const boxesExtra = boxes.length ? `<span class="cnt">${boxes.length}</span>` : '';
    const none = (NM.prefs || {}).agent === '';
    const connHtml = none ? '' : up ? `<div class="conn"><svg viewBox="0 0 24 24">${IC.check}</svg>Connected</div>` : `<div class="conn t-fail">Server not reachable</div>`;
    const where = String((NM.prefs || {}).agent || '').replace(/^https?:\/\//, '').replace(/:\d+$/, '');
    const pillClass = none ? 'lbl' : (up && fails === 0) ? 'pill ok' : 'pill bad';
    const pillText = none ? 'Not set up yet' : up && fails === 0 ? 'System: OK' : (!up ? 'System: no answer' : `System: ${fails} problem${fails !== 1 ? 's' : ''}`);
    NM.paint(document.getElementById('side'), `
    <div class="logo" data-peek="state">${NM.logo(NM.state(), 34)}<div><b>NAS Monitor</b><span>v4.5.1</span></div></div>
    <div class="grp">Overview</div>${nav('dashboard', 'dash', 'Dashboard')}${nav('issues', 'issues', 'Issues', issuesExtra)}
    <div class="grp">Server</div>${nav('performance', 'perf', 'Performance')}${nav('storage', 'storage', 'Storage')}${nav('backups', 'shield', 'Backups')}${nav('containers', 'box', 'Containers', boxesExtra)}${nav('network', 'net', 'Network')}${nav('jobs', 'jobs', 'Jobs')}${nav('cleanup', 'clean', 'Clean up')}${nav('updates', 'dl', 'Updates')}
    <div class="grp">Activity</div>${nav('laptop', 'laptop', 'Laptop')}${nav('log', 'log', 'Log')}
    <div class="sp"></div>${nav('settings', 'set', 'Settings')}
    <div class="foot">${where ? "Server: " + esc(where) : "No server yet"}${connHtml}</div>`, 'side');
    NM.paint(document.getElementById('head'), `
    <span class="host">${esc(sys.hostname || 'NAS')}</span><span class="pill num" data-peek="uptime" tabindex="0">Uptime: ${span(sys.uptime_s || '')}</span><button type="button" class="${pillClass}" data-page="issues" data-peek="state">${pillText}</button><span class="sp"></span>
    <button type="button" class="btn" data-ui="customize"><svg viewBox="0 0 24 24">${IC.set}</svg>Customize</button><button type="button" class="search" data-ui="find"><svg viewBox="0 0 24 24">${IC.search}</svg>Search<kbd>Ctrl K</kbd></button>
    <button type="button" class="bell${NM.view && NM.view.paused ? ' off' : ''}" aria-label="Notices" title="${NM.view && NM.view.paused ? 'Notices are paused' : 'Notices'}" data-ui="bell"><svg viewBox="0 0 24 24">${IC.bell}</svg>${issues.length ? `<i>${issues.length}</i>` : ''}</button>`, 'head');
};
})();
