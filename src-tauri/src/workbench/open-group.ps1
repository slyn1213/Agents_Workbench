# Navigate only the registered group in the installed Windows client.
# The captured pixels stay in memory. Only a short result code crosses back to the app.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Runtime.WindowsRuntime
Add-Type -ReferencedAssemblies System.Drawing -TypeDefinition @'
using System;
using System.Drawing;
using System.Runtime.InteropServices;
public static class ChatWindow {
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int left, top, right, bottom; }
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out Rect r);
    [DllImport("user32.dll")] static extern bool PrintWindow(IntPtr h,IntPtr dc,uint flags);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr FindWindow(string cls,string name);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    public static IntPtr Frame(int pid) {
        var h=FindWindow("FLUTTER_RUNNER_WIN32_WINDOW","ClawChat");uint owner;
        GetWindowThreadProcessId(h,out owner);return owner==(uint)pid ? h : IntPtr.Zero;
    }
    public static IntPtr Taskbar() {return FindWindow("Shell_TrayWnd",null);}
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h,int mode);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr h,IntPtr after,string cls,string name);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h,uint m,IntPtr w,IntPtr l);
    public static IntPtr View(IntPtr h) {return FindWindowEx(h,IntPtr.Zero,"FLUTTERVIEW",null);}
    [StructLayout(LayoutKind.Sequential)] public struct Point { public int x, y; }
    [DllImport("user32.dll")] static extern bool GetCursorPos(out Point p);
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
    [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h,uint mode);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags,uint x,uint y,uint data,UIntPtr extra);
    public static void ActivateTaskButton(IntPtr frame,IntPtr bar,int x,int y) {
        Point old, dest=new Point{x=x,y=y};
        if(GetForegroundWindow()==frame || GetAsyncKeyState(1)<0 || GetAsyncKeyState(2)<0 ||
           GetAncestor(WindowFromPoint(dest),2)!=bar || !GetCursorPos(out old)) return;
        if(!SetCursorPos(x,y)) return;
        try {
            Point current;
            if(GetCursorPos(out current) && current.x==x && current.y==y &&
               GetAncestor(WindowFromPoint(current),2)==bar && GetForegroundWindow()!=frame) {
                mouse_event(2,0,0,0,UIntPtr.Zero);mouse_event(4,0,0,0,UIntPtr.Zero);
            }
        } finally {
            Point current;
            if(GetCursorPos(out current) && current.x==x && current.y==y) SetCursorPos(old.x,old.y);
        }
    }
    public static Bitmap Capture(IntPtr frame,IntPtr flutter) {
        Rect r; GetClientRect(flutter,out r);
        if(r.right<150 || r.bottom<150 || (long)r.right*r.bottom>34000000) throw new Exception("window");
        var b=new Bitmap(r.right,r.bottom);
        using (var g=Graphics.FromImage(b)) { var dc=g.GetHdc(); bool ok;
            try {ok=PrintWindow(frame,dc,3);} finally {g.ReleaseHdc(dc);}
            if(!ok) { b.Dispose();throw new Exception("capture"); }
        }
        return b;
    }
    public static void Click(IntPtr h,int x,int y) {
        var pos=(IntPtr)((y<<16)|x);
        PostMessage(h,0x200,IntPtr.Zero,pos); PostMessage(h,0x201,(IntPtr)1,pos); PostMessage(h,0x202,IntPtr.Zero,pos);
    }
    public static void Search(IntPtr h,string title) {
        foreach(char c in title) PostMessage(h,0x102,(IntPtr)c,(IntPtr)1);
    }
}
'@
$null=[Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
$null=[Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]
$null=[Windows.Globalization.Language,Windows.Globalization,ContentType=WindowsRuntime]
$taskMethod=[System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {$_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq ('IAsyncOperation'+[char]96+'1')} | Select-Object -First 1
function Await($op,[Type]$type) {
    $task=$taskMethod.MakeGenericMethod($type).Invoke($null,@($op))
    if (!$task.Wait(3000)) {throw 'timeout'}
    $task.Result
}
function Read-Region($bitmap,$x,$y,$width,$height,$engine,$zoom=1) {
    $region=$bitmap.Clone([Drawing.Rectangle]::new($x,$y,$width,$height),$bitmap.PixelFormat)
    $scaled=[Drawing.Bitmap]::new($region,[int]($width*$zoom),[int]($height*$zoom))
    $memory=[IO.MemoryStream]::new()
    try {
        $scaled.Save($memory,[Drawing.Imaging.ImageFormat]::Png)
        $memory.Position=0
        $stream=[IO.WindowsRuntimeStreamExtensions]::AsRandomAccessStream($memory)
        $decoder=Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
        $software=Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap,Windows.Graphics.Imaging,ContentType=WindowsRuntime])
        try {
            $result=Await ($engine.RecognizeAsync($software)) ([Windows.Media.Ocr.OcrResult,Windows.Foundation,ContentType=WindowsRuntime])
            foreach($line in $result.Lines){
                $words=@($line.Words)
                if(!$words.Count){continue}
                $r=$words[0].BoundingRect
                [pscustomobject]@{Text=($line.Text -replace '\s',''); X=[int]($x+$r.X/$zoom); Y=[int]($y+$r.Y/$zoom); H=[int]($r.Height/$zoom); Words=$words}
            }
        } finally {$software.Dispose();$stream.Dispose()}
    } finally {$memory.Dispose();$region.Dispose();$scaled.Dispose()}
}
function Is-GroupTitle($bitmap) {
    # Try a trimmed band first at 150% scaling, then the original geometry.
    if (Test-TitleBand $bitmap 36 .32) {return $true}
    return (Test-TitleBand $bitmap 32 .57)
}
function Test-TitleBand($bitmap,$height,$fraction) {
    $x=[int]($bitmap.Width*.43)
    # Keep the header band clear of the window controls on wide, scaled displays.
    $lines=@(Read-Region $bitmap $x 0 ([int]($bitmap.Width*$fraction)) ([int]($height*$dpi)) $zh)
    foreach($line in $lines){
        if($line.Text -match ('^'+[regex]::Escape($env:AW_GROUP_NAME)+'(?:[（(]\d+[)）])?$')){return $true}
        if($line.Text -notmatch '看板(?:[（(]\d+[)）])?$' -or !$en){continue}
        $kanji=@($line.Words | Where-Object {$_.Text -eq '看' -or $_.Text -eq '看板'})
        if(!$kanji.Count){continue}
        $right=$x+[int]$kanji[0].BoundingRect.X
        $left=[math]::Max($x,$line.X-[int](12*$dpi))
        if($right -le $left){continue}
        $latin=@(Read-Region $bitmap $left 0 ($right-$left) ([int]($height*$dpi)) $en 3)
        if($latin.Text -contains $env:AW_GROUP_NAME){return $true}
    }
    return $false
}
function Open-Result {
    if ([ChatWindow]::GetForegroundWindow() -eq $frame) {return 'OPEN'}
    return 'BACKGROUND'
}
function Main {
    $null=[ChatWindow]::SetThreadDpiAwarenessContext([IntPtr](-4))
    $exe=Join-Path $env:LOCALAPPDATA 'Programs\ClawChat\ClawChat.exe'
    $frame=[IntPtr]::Zero
    for($i=0;$i -lt 24;$i++){
        $p=@(Get-Process ClawChat -ErrorAction SilentlyContinue | Where-Object {$_.Path -eq $exe})
        foreach($process in $p){$frame=[ChatWindow]::Frame($process.Id);if($frame -ne [IntPtr]::Zero){break}}
        if($frame -ne [IntPtr]::Zero){break}
        if(!$p.Count -and $i -eq 0){Start-Process -FilePath $exe}
        Start-Sleep -Milliseconds 250
    }
    if($frame -eq [IntPtr]::Zero){return 'WINDOW'}
    if([ChatWindow]::IsIconic($frame)){$null=[ChatWindow]::ShowWindowAsync($frame,9)}
    elseif(![ChatWindow]::IsWindowVisible($frame)){$null=[ChatWindow]::ShowWindowAsync($frame,5)}
    $null=[ChatWindow]::SetForegroundWindow($frame)
    Start-Sleep -Milliseconds 180
    if([ChatWindow]::GetForegroundWindow() -ne $frame){
        try {
            # Windows 11 taskbar exposes the target HWND as the button's AutomationId.
            # Click only that exact window's shell button, never a matching title or a desktop coordinate alone.
            Add-Type -AssemblyName UIAutomationClient, WindowsBase
            $barHandle=[ChatWindow]::Taskbar()
            $taskbar=[Windows.Automation.AutomationElement]::FromHandle($barHandle)
            $id='Window: 0x'+$frame.ToInt64().ToString('x')
            $condition=[Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::AutomationIdProperty,$id)
            $buttons=@($taskbar.FindAll(4,$condition))
            if($buttons.Count -eq 1 -and !$buttons[0].Current.IsOffscreen){
                $rect=$buttons[0].Current.BoundingRectangle
                $pt=[Windows.Point]::new($rect.X+$rect.Width/2,$rect.Y+$rect.Height/2)
                $hit=[Windows.Automation.AutomationElement]::FromPoint($pt)
                if($hit.Current.AutomationId -eq $id -or $hit.Current.NativeWindowHandle -eq $barHandle.ToInt64()){
                    [ChatWindow]::ActivateTaskButton($frame,$barHandle,[int]$pt.X,[int]$pt.Y)
                    for($i=0;$i -lt 12 -and [ChatWindow]::GetForegroundWindow() -ne $frame;$i++){Start-Sleep -Milliseconds 80}
                }
            }
        } catch { $null=[ChatWindow]::SetForegroundWindow($frame) }
    }
    # Shell activation and Flutter's URI handler may finish in either order.
    # Wait for a stable restored client before reading pixels or claiming focus.
    $stable=0
    for($i=0;$i -lt 14;$i++){
        Start-Sleep -Milliseconds 110
        if([ChatWindow]::IsIconic($frame)){
            if($i -ge 3){break}
            $stable=0
            $i=3
            $null=[ChatWindow]::ShowWindowAsync($frame,9)
            Start-Sleep -Milliseconds 220
            $null=[ChatWindow]::SetForegroundWindow($frame)
            continue
        }
        if([ChatWindow]::IsWindowVisible($frame)){
            $stable++
            if($stable -ge 6){break}
        }else{$stable=0}
    }
    if($stable -lt 6 -or [ChatWindow]::IsIconic($frame)){return 'FOCUS'}

    $view=[ChatWindow]::View($frame)
    if(!$view.ToInt64()){return 'FOCUS'}
    $dpi=[ChatWindow]::GetDpiForWindow($view)/96.0
    $zh=[Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage([Windows.Globalization.Language]::new('zh-Hans'))
    $en=[Windows.Media.Ocr.OcrEngine]::TryCreateFromLanguage([Windows.Globalization.Language]::new('en-US'))
    if(!$zh){return 'LANG'}
    $typed=$false
    for($pass=0;$pass -lt 2;$pass++){
        if([ChatWindow]::IsIconic($frame)){return 'FOCUS'}
        $bitmap=[ChatWindow]::Capture($frame,$view)
        try {
            if(Is-GroupTitle $bitmap){return (Open-Result)}
            # Limit matching to the conversation list. Exclude message contents and timestamp column.
            $width=[int][Math]::Min($bitmap.Width*.4,320*$dpi)
            $height=[Math]::Min($bitmap.Height,3800)
            $lines=@(Read-Region $bitmap 0 0 $width $height $zh)
            $search=@($lines | Where-Object {$_.Text -match '^(搜索会话|搜索聊天|Searchchats|Searchconversations)$' -and $_.Y -lt 110*$dpi})
            $history=@($lines | Where-Object {$_.Text -eq '聊天记录'})
            $stop=if($history.Count){$history[0].Y}else{$height}
            $matches=@($lines | Where-Object {$_.Text -ceq $env:AW_GROUP_NAME -and $_.Y -gt 110*$dpi -and $_.Y -lt $stop})
            if($matches.Count -gt 1){return 'MULTIPLE'}
            if($matches.Count -eq 1){
                $row=$matches[0]
                [ChatWindow]::Click($view,($row.X+5),($row.Y+[int]($row.H/2)))
                break
            }
            if($typed -or $search.Count -ne 1){return 'SEARCH'}
            [ChatWindow]::Click($view,($search[0].X+5),($search[0].Y+[int]($search[0].H/2)))
            Start-Sleep -Milliseconds 140
            if([ChatWindow]::GetForegroundWindow() -ne $frame){return 'FOCUS'}
            [ChatWindow]::Search($view,$env:AW_GROUP_NAME)
            $typed=$true
            Start-Sleep -Milliseconds 450
        } finally {$bitmap.Dispose()}
    }
    foreach($delay in 180,350,500){
        Start-Sleep -Milliseconds $delay
        if([ChatWindow]::IsIconic($frame)){return 'FOCUS'}
        $bitmap=[ChatWindow]::Capture($frame,$view)
        try{if(Is-GroupTitle $bitmap){return (Open-Result)}}finally{$bitmap.Dispose()}
    }
    return 'TITLE'
}
try { [Console]::WriteLine((Main)) } catch { [Console]::WriteLine('UNAVAILABLE') }