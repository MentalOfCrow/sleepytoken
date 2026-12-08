Output docs/assets/night.gif

Set Shell "zsh"
Set FontSize 16
Set Width 1240
Set Height 860
Set Padding 28
Set Theme "Catppuccin Mocha"
Set TypingSpeed 45ms
Set CursorBlink false

Hide
Type "export PATH=$SLEEPYTOKEN_BIN:$PATH CLICOLOR_FORCE=1 PS1='$ ' && sleepytoken() { command sleepytoken replay docs/demo-night --seconds 20; } && clear"
Enter
Show

Sleep 600ms
Type "sleepytoken run --until 07:30"
Sleep 400ms
Enter
Sleep 24s
