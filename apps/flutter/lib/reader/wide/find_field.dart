import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/hint_ink.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

class FindField extends StatefulWidget {
  const FindField(
    this.label, {
    required this.changed,
    this.entered,
    this.reached,
    this.field,
    this.focus,
    this.wait = Duration.zero,
    this.glass = true,
    super.key,
  });
  final String label;
  final ValueChanged<String> changed;
  final VoidCallback? entered, reached;
  final TextEditingController? field;
  final FocusNode? focus;
  final Duration wait;
  final bool glass;

  static const height = 44.0;
  static final _here = <_FindFieldState>[];

  static bool reach() {
    for (final one in _here.reversed) {
      if (!one.mounted || !one._shown) continue;
      if (!one._focus.hasFocus) one.widget.reached?.call();
      one._focus.requestFocus();
      return true;
    }
    return false;
  }

  @override
  State<FindField> createState() => _FindFieldState();
}

class _FindFieldState extends State<FindField> {
  late final _field = widget.field ?? TextEditingController();
  late final _focus = widget.focus ?? FocusNode(debugLabel: 'Find on page');
  Timer? _pause;
  String _said = '';

  bool get _shown =>
      TickerMode.valuesOf(context).enabled &&
      (ModalRoute.of(context)?.isCurrent ?? true);

  @override
  void initState() {
    super.initState();
    _said = _field.text.trim();
    _field.addListener(_typed);
    FindField._here.add(this);
  }

  @override
  void dispose() {
    FindField._here.remove(this);
    _pause?.cancel();
    _field.removeListener(_typed);
    if (widget.field == null) _field.dispose();
    if (widget.focus == null) _focus.dispose();
    super.dispose();
  }

  void _typed() {
    final now = _field.text.trim();
    if (now == _said) return;
    _said = now;
    _pause?.cancel();
    if (now.isEmpty || widget.wait == Duration.zero) {
      widget.changed(now);
    } else {
      _pause = Timer(widget.wait, () => widget.changed(now));
    }
  }

  void _enter() {
    final open = widget.entered;
    if (open == null || _field.text.trim().isEmpty) return _focus.unfocus();
    open();
  }

  void _escape() {
    if (_field.text.isEmpty) return _focus.unfocus();
    _field.clear();
  }

  @override
  Widget build(BuildContext context) {
    final field = SizedBox(
      height: FindField.height,
      child: Material(
        type: MaterialType.transparency,
        child: CallbackShortcuts(
          bindings: {const SingleActivator(LogicalKeyboardKey.escape): _escape},
          child: _content(context),
        ),
      ),
    );
    if (widget.glass) return GlassSurface(child: field);
    return DecoratedBox(
      decoration: BoxDecoration(
        color: tabFill(Tones.of(context)),
        borderRadius: BorderRadius.circular(FindField.height / 2),
      ),
      child: field,
    );
  }

  Widget _content(BuildContext context) {
    final ink = Tones.of(context).ink;
    return Row(
      children: [
        SizedBox(
          width: 42,
          child: Center(child: WpGlyph(Icons.search, size: 19, color: ink)),
        ),
        Expanded(
          child: MediaQuery.withClampedTextScaling(
            maxScaleFactor: 1.4,
            child: ListenableBuilder(
              listenable: _field,
              builder: (context, child) => Semantics(
                container: true,
                label: _field.text.isEmpty ? null : widget.label,
                child: child,
              ),
              child: TextField(
                controller: _field,
                focusNode: _focus,
                autocorrect: false,
                textInputAction: TextInputAction.search,
                inputFormatters: [LengthLimitingTextInputFormatter(100)],
                style: type(PhoneText.body.size, color: ink, tracking: -.2),
                onEditingComplete: _enter,
                decoration: InputDecoration(
                  isCollapsed: true,
                  filled: false,
                  border: InputBorder.none,
                  hintText: widget.label,
                  hintMaxLines: 1,
                  hintStyle: type(
                    PhoneText.body.size,
                    color: hintInk(context),
                    tracking: -.2,
                  ),
                ),
              ),
            ),
          ),
        ),
        ListenableBuilder(
          listenable: _field,
          builder: (context, _) => _field.text.isEmpty
              ? const SizedBox(width: 14)
              : circle(
                  context.words.wideFindClear,
                  Icons.cancel,
                  _field.clear,
                  flat: true,
                  tint: ink,
                ),
        ),
      ],
    );
  }
}
