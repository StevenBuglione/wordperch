import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/wp_glyph.dart';
import '../../i18n/language.dart';

class SearchField extends StatefulWidget {
  const SearchField(
    this.input,
    this.editor,
    this.change, {
    required this.scroll,
    required this.hint,
    super.key,
  });
  final TextEditingController input;
  final GlobalKey<EditableTextState> editor;
  final ValueChanged<String> change;
  final ScrollController scroll;
  final String hint;

  @override
  State<SearchField> createState() => _SearchFieldState();
}

class _SearchFieldState extends State<SearchField> {
  static const _size = 58.0, _beside = 400.0, _grown = 1.15;
  final _never = FocusNode(
    debugLabel: 'Search text',
    canRequestFocus: false,
    skipTraversal: true,
  );

  @override
  void dispose() {
    _never.dispose();
    super.dispose();
  }

  bool get _moved => widget.scroll.hasClients && widget.scroll.offset > 24;

  @override
  Widget build(BuildContext context) {
    final ink = Tones.of(context).ink;
    final style = type(_size, weight: FontWeight.w700, color: ink);
    return SizedBox(
      height: math.max(
        72,
        MediaQuery.textScalerOf(
              context,
            ).clamp(maxScaleFactor: _grown).scale(_size) *
            1.26,
      ),
      child: Row(
        children: [
          WpGlyph(Icons.search, size: 60, color: ink.withValues(alpha: .55)),
          const SizedBox(width: 28),
          Expanded(
            child: ListenableBuilder(
              listenable: Listenable.merge([widget.input, widget.scroll]),
              builder: (context, _) => Align(
                alignment: AlignmentDirectional.centerStart,
                child: ConstrainedBox(
                  constraints: BoxConstraints(
                    maxWidth: _moved ? _beside : double.infinity,
                  ),
                  child: _line(context, style),
                ),
              ),
            ),
          ),
          SizedBox(
            width: 1,
            height: 1,
            child: ExcludeSemantics(
              child: Opacity(
                opacity: 0,
                child: EditableText(
                  key: widget.editor,
                  controller: widget.input,
                  focusNode: _never,
                  style: style,
                  cursorColor: ink,
                  backgroundCursorColor: ink,
                  autocorrect: false,
                  enableSuggestions: false,
                  keyboardType: TextInputType.none,
                  textInputAction: TextInputAction.done,
                  onChanged: widget.change,
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }

  Widget _line(BuildContext context, TextStyle style) {
    final ink = Tones.of(context).ink;
    final typed = widget.input.text;
    final caret = Container(width: 4, height: 60, color: ink);
    return Semantics(
      textField: true,
      label: widget.hint,
      value: typed,
      liveRegion: true,
      excludeSemantics: true,
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        reverse: true,
        physics: const NeverScrollableScrollPhysics(),
        child: MediaQuery.withClampedTextScaling(
          maxScaleFactor: _grown,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              if (typed.isEmpty) ...[caret, const SizedBox(width: 8)],
              Text(
                typed.isEmpty ? widget.hint : typed,
                maxLines: 1,
                style: typed.isEmpty
                    ? style.copyWith(color: ink.withValues(alpha: .3))
                    : style,
              ),
              if (typed.isNotEmpty) ...[const SizedBox(width: 5), caret],
            ],
          ),
        ),
      ),
    );
  }
}

class PhoneOffer extends StatelessWidget {
  const PhoneOffer(this.phone, {super.key});
  final ValueListenable<bool> phone;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: phone,
    builder: (context, here, _) {
      if (!here) return const SizedBox.shrink();
      final ink = Tones.of(context).ink;
      return Container(
        constraints: const BoxConstraints(minHeight: 70),
        padding: const EdgeInsets.symmetric(horizontal: 24),
        decoration: BoxDecoration(
          color: ink.withValues(alpha: .1),
          borderRadius: BorderRadius.circular(35),
        ),
        child: Row(
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: 12,
          children: [
            WpGlyph(Icons.phone_iphone, size: 28, color: ink),
            Flexible(
              child: text(
                context.words.tvTypeOrTalkOnPhone,
                24,
                weight: FontWeight.w600,
                lines: 1,
              ),
            ),
          ],
        ),
      );
    },
  );
}
