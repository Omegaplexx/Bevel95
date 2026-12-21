# An isolated standard Win32 window with BOTH non-client scrollbars for regression tests.
$ErrorActionPreference = 'Stop'
Add-Type -TypeDefinition @'
using System;using System.Runtime.InteropServices;
public static class FrameScratch {
 delegate IntPtr WindowProc(IntPtr h,uint m,IntPtr w,IntPtr l);
 [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)]struct WC {public uint Style;public WindowProc Proc;public int C1,C2;public IntPtr Module,Icon,Cursor,Brush;public string Menu,Name;}
 [StructLayout(LayoutKind.Sequential)]struct POINT{public int X,Y;}
 [StructLayout(LayoutKind.Sequential)]struct MSG{public IntPtr H;public uint M;public UIntPtr W;public IntPtr L;public uint T;public POINT P;public uint Private;}
 [StructLayout(LayoutKind.Sequential)]struct SI{public uint Size,Mask;public int Min,Max;public uint Page;public int Pos,Track;}
 [DllImport("kernel32.dll",CharSet=CharSet.Unicode)]static extern IntPtr GetModuleHandle(string n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern ushort RegisterClass(ref WC c);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr CreateWindowEx(uint ex,string c,string t,uint s,int x,int y,int w,int h,IntPtr p,IntPtr menu,IntPtr mod,IntPtr data);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern IntPtr DefWindowProc(IntPtr h,uint m,IntPtr w,IntPtr l);
 [DllImport("user32.dll")]static extern void PostQuitMessage(int c);
 [DllImport("user32.dll")]static extern int GetMessage(out MSG m,IntPtr h,uint a,uint b);
 [DllImport("user32.dll")]static extern bool TranslateMessage(ref MSG m);
 [DllImport("user32.dll")]static extern IntPtr DispatchMessage(ref MSG m);
 [DllImport("user32.dll")]static extern int SetScrollInfo(IntPtr h,int bar,ref SI s,bool redraw);
 [DllImport("user32.dll")]static extern IntPtr LoadCursor(IntPtr h,IntPtr n);
 [DllImport("user32.dll")]static extern IntPtr LoadIcon(IntPtr h,IntPtr n);
 [DllImport("user32.dll")]static extern bool SetProcessDpiAwarenessContext(IntPtr c);
 [DllImport("user32.dll")]static extern bool ShowWindow(IntPtr h,int n);
 static readonly WindowProc Callback=WndProc;
 static IntPtr WndProc(IntPtr h,uint m,IntPtr w,IntPtr l){if(m==2){PostQuitMessage(0);return IntPtr.Zero;}return DefWindowProc(h,m,w,l);}
 public static void Run(){
  SetProcessDpiAwarenessContext(new IntPtr(-4));
  var c=new WC{Proc=Callback,Module=GetModuleHandle(null),Name="Bevel95ScratchScrollFrame",Icon=LoadIcon(IntPtr.Zero,new IntPtr(32512)),Cursor=LoadCursor(IntPtr.Zero,new IntPtr(32512)),Brush=new IntPtr(6)};
  if(RegisterClass(ref c)==0)throw new Exception("Scratch class failed");
  var h=CreateWindowEx(0,c.Name,"Bevel95 scratch - native scrollbars",0x10ff0000,120,100,700,500,IntPtr.Zero,IntPtr.Zero,c.Module,IntPtr.Zero);
  if(h==IntPtr.Zero)throw new Exception("Scratch window failed");
  ShowWindow(h,5);ShowWindow(h,5);
  var si=new SI{Size=(uint)Marshal.SizeOf(typeof(SI)),Mask=7,Min=0,Max=1000,Page=100,Pos=0};
  SetScrollInfo(h,0,ref si,true);SetScrollInfo(h,1,ref si,true);
  MSG m;while(GetMessage(out m,IntPtr.Zero,0,0)>0){TranslateMessage(ref m);DispatchMessage(ref m);}
  GC.KeepAlive(Callback);
 }
}
'@
[FrameScratch]::Run()
