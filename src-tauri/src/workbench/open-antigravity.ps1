# Use only Antigravity's own conversation links and search control.
# No clipboard, global keystrokes, mouse coordinates or agent commands.
$ErrorActionPreference = 'Stop'
$target = $env:WM_AG_CONVERSATION
$exe = [System.IO.Path]::GetFullPath($env:WM_AG_PROGRAM)
if ($target -notmatch '^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$') { exit 2 }
Add-Type -AssemblyName UIAutomationClient,UIAutomationTypes
Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;
public static class AgWindow {
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h,int cmd);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
}
"@
$ae = [System.Windows.Automation.AutomationElement]
$tree = [System.Windows.Automation.TreeScope]::Descendants
$ct = [System.Windows.Automation.ControlType]
$value = [System.Windows.Automation.ValuePattern]::Pattern
$invoke = [System.Windows.Automation.InvokePattern]::Pattern
function Find-AgControls($type, $name) {
    $cond = [System.Windows.Automation.PropertyCondition]::new($ae::ControlTypeProperty, $type)
    if ($name) {
        $label = [System.Windows.Automation.PropertyCondition]::new($ae::NameProperty, $name)
        $cond = [System.Windows.Automation.AndCondition]::new($cond, $label)
    }
    $root.FindAll($tree, $cond)
}
function Get-AgAddress($element) {
    $pattern = $null
    if ($element.TryGetCurrentPattern($value, [ref]$pattern)) {
        $url = $pattern.Current.Value
        if ($url -match '^http://127\.0\.0\.1:\d+/') { return [uri]$url }
    }
}
function Get-AgPage {
    foreach ($doc in (Find-AgControls $ct::Document)) {
        if ($doc.Current.AutomationId -eq 'RootWebArea') {
            $address = Get-AgAddress $doc
            if ($address) { return $address }
        }
    }
}
function Get-AgPicker {
    Find-AgControls $ct::ComboBox 'Search for conversations...' | Where-Object { !$_.Current.IsOffscreen } | Select-Object -First 1
}
function Confirm-AgDestination {
    for ($i = 0; $i -lt 40; $i++) {
        Start-Sleep -Milliseconds 120
        $page = Get-AgPage
        if ($page.Authority -eq $origin -and $page.AbsolutePath -eq $path -and !(Get-AgPicker)) {
            if ([AgWindow]::GetForegroundWindow() -eq $hwnd) { 'OPEN' } else { 'BACKGROUND' }
            exit
        }
    }
    'MISMATCH'
    exit
}
$path = "/c/$target"
$apps = @(Get-Process -Name Antigravity -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe })
if (!($apps | Where-Object MainWindowHandle -ne 0)) {
    Start-Process -FilePath $exe -WindowStyle Normal
}
$timer = [Diagnostics.Stopwatch]::StartNew()
do {
    $windows = @(Get-Process -Name Antigravity -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Path -eq $exe })
    if ($windows.Count -gt 1) { 'MULTIPLE'; exit }
    if ($windows.Count -eq 1) {
        $hwnd = $windows[0].MainWindowHandle
        if ([AgWindow]::IsIconic($hwnd)) { [void][AgWindow]::ShowWindowAsync($hwnd,9) }
        $root = $ae::FromHandle($hwnd)
        $current = Get-AgPage
        if ($current) {
            $origin = $current.Authority
            $search = Find-AgControls $ct::Button 'Search Conversations' | Select-Object -First 1
            if ($search -or $current.AbsolutePath -eq $path) { break }
        }
    }
    Start-Sleep -Milliseconds 200
} while ($timer.Elapsed.TotalSeconds -lt 14)
if (!$current) { 'WINDOW'; exit }
[void][AgWindow]::SetForegroundWindow($hwnd)
$picker = Get-AgPicker
if (!$picker) {
    if ($current.AbsolutePath -eq $path) { Confirm-AgDestination }
    foreach ($link in (Find-AgControls $ct::Hyperlink)) {
        if ($link.Current.ClassName -notlike 'agy-button *') { continue }
        $href = Get-AgAddress $link
        if ($href.Authority -eq $origin -and $href.AbsolutePath -eq $path) {
            $link.GetCurrentPattern($invoke).Invoke()
            Confirm-AgDestination
        }
    }
    if (!$search) { 'SEARCH'; exit }
    $search.GetCurrentPattern($invoke).Invoke()
    for ($i = 0; $i -lt 30 -and !$picker; $i++) {
        Start-Sleep -Milliseconds 100
        $picker = Get-AgPicker
    }
}
if (!$picker) { 'SEARCH'; exit }
$inputValue = $picker.GetCurrentPattern($value)
if ($inputValue.Current.Value -and $inputValue.Current.Value -ne $target) { 'BUSY'; exit }
if (!$inputValue.Current.Value) { $inputValue.SetValue($target) }
for ($i = 0; $i -lt 50; $i++) {
    Start-Sleep -Milliseconds 120
    if ($inputValue.Current.Value -ne $target) { 'BUSY'; exit }
    $results = @(Find-AgControls $ct::ListItem | Where-Object {
        $_.Current.ClassName -like '*cursor-pointer*' -and $_.Current.Name -match "(?:^|\s)$target(?:\s|$)"
    })
    if ($results.Count -gt 1) { 'MULTIPLE'; exit }
    if ($results.Count -eq 1 -and $inputValue.Current.Value -eq $target) {
        $results[0].GetCurrentPattern($invoke).Invoke()
        Confirm-AgDestination
    }
}
'NOTFOUND'
