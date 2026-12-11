#Requires -Version 5.1
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][int]$AppProcessId,
    [Parameter(Mandatory = $true)][string]$HistoryPath,
    [Parameter(Mandatory = $true)][int]$ClientX,
    [Parameter(Mandatory = $true)][int]$ClientY,
    [Parameter(Mandatory = $true)][int]$ViewportWidth,
    [Parameter(Mandatory = $true)][int]$ViewportHeight
)

$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
if (![Environment]::UserInteractive -or (Get-Process -Id $PID).SessionId -eq 0) {
    throw "El arrastre nativo requiere el escritorio interactivo del runner de QA."
}
$fixture = Get-Item -LiteralPath $HistoryPath
if ($fixture.PSIsContainer -or $fixture.Name -ne "sesión de prueba.txt") {
    throw "El origen de arrastre solo acepta el TXT sintético del recorrido."
}
Add-Type -ReferencedAssemblies System.dll, System.Drawing.dll, System.Windows.Forms.dll -TypeDefinition @'
using System;
using System.Collections.Specialized;
using System.ComponentModel;
using System.Diagnostics;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

public static class AiSuitedQaFileDrop
{
    private const uint LeftDown = 0x0002;
    private const uint LeftUp = 0x0004;
    private const int LeftButton = 0x01;
    private const uint RootAncestor = 2;
    private static readonly IntPtr PerMonitorAwareV2 = new IntPtr(-4);

    [StructLayout(LayoutKind.Sequential)]
    private struct PointNative
    {
        public int X;
        public int Y;

        public PointNative(int x, int y) { X = x; Y = y; }
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct RectNative
    {
        public int Left, Top, Right, Bottom;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct MouseInput
    {
        public int X, Y;
        public uint Data, Flags, Time;
        public UIntPtr Extra;
    }

    // MouseInput is the largest member of the Win32 INPUT union.
    [StructLayout(LayoutKind.Sequential)]
    private struct Input
    {
        public uint Kind;
        public MouseInput Mouse;
    }

    [DllImport("user32.dll", SetLastError = true)]
    private static extern uint SendInput(uint count, Input[] input, int size);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool SetCursorPos(int x, int y);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool GetCursorPos(out PointNative point);

    [DllImport("user32.dll")]
    private static extern short GetAsyncKeyState(int virtualKey);

    [DllImport("user32.dll")]
    private static extern IntPtr WindowFromPoint(PointNative point);

    [DllImport("user32.dll")]
    private static extern IntPtr GetAncestor(IntPtr window, uint flags);

    [DllImport("user32.dll")]
    private static extern bool IsWindowVisible(IntPtr window);

    [DllImport("user32.dll")]
    private static extern bool IsIconic(IntPtr window);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool GetClientRect(IntPtr window, out RectNative bounds);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern bool ClientToScreen(IntPtr window, ref PointNative point);

    [DllImport("user32.dll", SetLastError = true)]
    private static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);

    private static void Button(uint flags)
    {
        var input = new Input[1];
        input[0].Mouse.Flags = flags;
        if (SendInput(1, input, Marshal.SizeOf(typeof(Input))) != 1)
            throw new Win32Exception(Marshal.GetLastWin32Error(), "SendInput no pudo enviar el botón del ratón.");
    }

    private static void Move(PointNative point)
    {
        if (!SetCursorPos(point.X, point.Y))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "No se pudo mover el cursor en el escritorio de QA.");
    }

    private static void CheckWindowAt(PointNative point, IntPtr expected, string role)
    {
        IntPtr hit = WindowFromPoint(point);
        if (hit == IntPtr.Zero || GetAncestor(hit, RootAncestor) != expected)
            throw new InvalidOperationException("El punto del " + role + " está cubierto o pertenece a otra ventana.");
    }

    private static PointNative ToScreen(IntPtr window, int x, int y, int width, int height)
    {
        if (width <= 0 || height <= 0 || x < 0 || y < 0 || x >= width || y >= height)
            throw new ArgumentOutOfRangeException("Coordenadas fuera del área visible de aiSuited.");
        RectNative client;
        if (!GetClientRect(window, out client))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "No se pudo leer el área cliente de aiSuited.");
        int scaledX = (int)((long)x * (client.Right - client.Left) / width);
        int scaledY = (int)((long)y * (client.Bottom - client.Top) / height);
        var point = new PointNative(scaledX, scaledY);
        if (!ClientToScreen(window, ref point))
            throw new Win32Exception(Marshal.GetLastWin32Error(), "No se pudo ubicar el destino del arrastre.");
        return point;
    }

    public static string Run(int appId, string file, int x, int y, int width, int height)
    {
        if (Thread.CurrentThread.GetApartmentState() != ApartmentState.STA)
            throw new InvalidOperationException("Ejecuta PowerShell con -STA para usar OLE.");

        IntPtr oldDpi = SetThreadDpiAwarenessContext(PerMonitorAwareV2);
        if (oldDpi == IntPtr.Zero)
            throw new Win32Exception(Marshal.GetLastWin32Error(), "No se pudo activar el contexto DPI del helper.");
        try
        {
            using (Process app = Process.GetProcessById(appId))
            using (Process helper = Process.GetCurrentProcess())
            {
                if (app.SessionId != helper.SessionId)
                    throw new InvalidOperationException("aiSuited debe estar en la misma sesión de escritorio que el helper.");
                IntPtr target = app.MainWindowHandle;
                if (target == IntPtr.Zero || !IsWindowVisible(target) || IsIconic(target))
                    throw new InvalidOperationException("La ventana de aiSuited debe estar visible.");
                PointNative destination = ToScreen(target, x, y, width, height);
                CheckWindowAt(destination, target, "destino de aiSuited");
                return Drag(target, destination, file);
            }
        }
        finally { SetThreadDpiAwarenessContext(oldDpi); }
    }

    private static string Drag(IntPtr target, PointNative destination, string file)
    {
        const int sourceWidth = 180, sourceHeight = 58, margin = 20;
        Rectangle desktop = Screen.FromPoint(new Point(destination.X, destination.Y)).WorkingArea;
        int sourceX = destination.X < desktop.Left + desktop.Width / 2
            ? desktop.Right - sourceWidth - margin : desktop.Left + margin;
        int sourceY = desktop.Bottom - sourceHeight - margin;
        var bounds = new Rectangle(sourceX, sourceY, sourceWidth, sourceHeight);
        if (!desktop.Contains(bounds) || bounds.Contains(destination.X, destination.Y))
            throw new InvalidOperationException("No hay sitio para una ventana origen separada del destino.");

        var files = new StringCollection();
        files.Add(file);
        var data = new DataObject();
        data.SetFileDropList(files);

        using (var source = new Form())
        using (var started = new ManualResetEventSlim())
        using (var finished = new ManualResetEventSlim())
        using (var cancelled = new ManualResetEventSlim())
        {
            source.Text = "aiSuited QA FileDrop";
            source.StartPosition = FormStartPosition.Manual;
            source.AutoScaleMode = AutoScaleMode.None;
            source.FormBorderStyle = FormBorderStyle.None;
            source.Bounds = bounds;
            source.TopMost = true;
            source.ShowInTaskbar = false;
            source.BackColor = Color.White;
            source.ForeColor = Color.Black;
            source.Paint += delegate(object sender, PaintEventArgs args) {
                TextRenderer.DrawText(args.Graphics, source.Text, source.Font, source.ClientRectangle,
                    source.ForeColor, TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter);
            };

            DragDropEffects effect = DragDropEffects.None;
            Exception oleError = null;
            Exception inputError = null;
            source.QueryContinueDrag += delegate(object sender, QueryContinueDragEventArgs args) {
                if (cancelled.IsSet) args.Action = DragAction.Cancel;
            };
            source.MouseDown += delegate(object sender, MouseEventArgs args) {
                if (args.Button != MouseButtons.Left || started.IsSet) return;
                started.Set();
                try { effect = source.DoDragDrop(data, DragDropEffects.Copy); }
                catch (Exception error) { oleError = error; }
                finally { finished.Set(); }
            };

            Thread worker = null;
            source.Shown += delegate {
                IntPtr sourceHandle = source.Handle;
                Point from = source.PointToScreen(new Point(source.ClientSize.Width / 2, source.ClientSize.Height / 2));
                var origin = new PointNative(from.X, from.Y);
                worker = new Thread(delegate() {
                    IntPtr oldDpi = SetThreadDpiAwarenessContext(PerMonitorAwareV2);
                    PointNative previous = new PointNative();
                    bool restoreCursor = false, pressed = false;
                    try {
                        if (oldDpi == IntPtr.Zero)
                            throw new InvalidOperationException("No se pudo activar el DPI del hilo de entrada.");
                        restoreCursor = GetCursorPos(out previous);
                        if (GetAsyncKeyState(LeftButton) < 0)
                            throw new InvalidOperationException("Ya había un botón del ratón pulsado.");
                        CheckWindowAt(origin, sourceHandle, "origen de QA");
                        CheckWindowAt(destination, target, "destino de aiSuited");
                        Move(origin);
                        Button(LeftDown);
                        pressed = true;
                        if (!started.Wait(3000))
                            throw new TimeoutException("La ventana de QA no recibió la pulsación del ratón.");
                        Thread.Sleep(180);
                        CheckWindowAt(destination, target, "destino de aiSuited");
                        Move(destination);
                        Thread.Sleep(600);
                        CheckWindowAt(destination, target, "destino de aiSuited");
                        PointNative current;
                        if (!GetCursorPos(out current) || current.X != destination.X || current.Y != destination.Y)
                            throw new InvalidOperationException("La posición del cursor cambió durante el arrastre de QA.");
                    }
                    catch (Exception error) {
                        inputError = error;
                        cancelled.Set();
                    }
                    finally {
                        if (pressed) {
                            try { Button(LeftUp); }
                            catch (Exception error) { if (inputError == null) inputError = error; }
                        }
                        if (started.IsSet && !finished.Wait(5000) && inputError == null)
                            inputError = new TimeoutException("OLE no confirmó el final del arrastre.");
                        if (restoreCursor) SetCursorPos(previous.X, previous.Y);
                        if (oldDpi != IntPtr.Zero) SetThreadDpiAwarenessContext(oldDpi);
                        source.BeginInvoke((MethodInvoker)source.Close);
                    }
                });
                worker.IsBackground = true;
                worker.Start();
            };

            Application.Run(source);
            if (worker == null || !worker.Join(2000))
                throw new TimeoutException("No terminó el hilo de entrada del arrastre de QA.");
            if (inputError != null) throw inputError;
            if (oleError != null) throw oleError;
            if (effect != DragDropEffects.Copy)
                throw new InvalidOperationException("aiSuited no aceptó el FileDrop OLE como Copy: " + effect);
            return "Windows OLE FileDrop (CF_HDROP), Copy";
        }
    }
}
'@

[AiSuitedQaFileDrop]::Run($AppProcessId, $fixture.FullName, $ClientX, $ClientY, $ViewportWidth, $ViewportHeight)
