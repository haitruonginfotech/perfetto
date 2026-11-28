// Ô bấm được bằng remote / tay cầm: viền sáng + phóng to khi được chọn, tự cuộn vào giữa tầm nhìn.
import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import 'theme.dart';

class TvFocus extends StatefulWidget {
  final Widget Function(BuildContext context, bool focused) builder;
  final VoidCallback? onTap;
  final VoidCallback? onMenu; // nút Menu trên remote / nhấn giữ
  final bool autofocus;
  final FocusNode? focusNode;
  final double scale;
  final BorderRadius radius;
  final ValueChanged<bool>? onFocus;
  final Color glow; // màu vầng sáng neon khi được chọn

  const TvFocus({super.key, required this.builder, this.onTap, this.onMenu, this.autofocus = false, this.focusNode,
      this.scale = 1.06, this.radius = const BorderRadius.all(Radius.circular(10)), this.onFocus, this.glow = neonCyan});

  @override
  State<TvFocus> createState() => _TvFocusState();
}

class _TvFocusState extends State<TvFocus> {
  bool _focused = false;

  @override
  Widget build(BuildContext context) {
    return FocusableActionDetector(
      focusNode: widget.focusNode,
      autofocus: widget.autofocus,
      onFocusChange: (f) {
        setState(() => _focused = f);
        widget.onFocus?.call(f);
        if (f) {
          Scrollable.ensureVisible(context, alignment: 0.5, duration: const Duration(milliseconds: 180), curve: Curves.easeOut);
        }
      },
      shortcuts: const {
        SingleActivator(LogicalKeyboardKey.contextMenu): _MenuIntent(),
        SingleActivator(LogicalKeyboardKey.gameButtonY): _MenuIntent(),
      },
      actions: {
        ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: (_) => widget.onTap?.call()),
        _MenuIntent: CallbackAction<_MenuIntent>(onInvoke: (_) => widget.onMenu?.call()),
      },
      child: GestureDetector(
        onTap: widget.onTap,
        onLongPress: widget.onMenu,
        child: AnimatedScale(
          scale: _focused ? widget.scale : 1.0,
          duration: const Duration(milliseconds: 140),
          child: AnimatedContainer(
            duration: const Duration(milliseconds: 140),
            decoration: BoxDecoration(
              borderRadius: widget.radius,
              border: Border.all(color: _focused ? Colors.white : Colors.transparent, width: 2.5),
              boxShadow: _focused ? neonGlow(widget.glow, blur: 22, alpha: 0.75, spread: 1) : null,
            ),
            child: widget.builder(context, _focused),
          ),
        ),
      ),
    );
  }
}

class _MenuIntent extends Intent {
  const _MenuIntent();
}
