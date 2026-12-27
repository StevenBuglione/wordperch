import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'library_find.dart';

const _size = 17.0;

TextStyle searchType(BuildContext context) =>
    type(_size, color: Tones.of(context).ink, tracking: -.32, optical: true);

InputDecoration searchLook(
  BuildContext context, {
  required Widget hint,
  VoidCallback? clear,
}) {
  final ink = Tones.of(context).ink;
  return InputDecoration(
    filled: false,
    isDense: true,
    hint: hint,
    prefixIcon: WpGlyph(Icons.search, size: 20, color: ink),
    prefixIconConstraints: const BoxConstraints(minHeight: 44, minWidth: 44),
    suffixIcon: clear == null
        ? null
        : circle(
            context.words.notesClearSearch,
            Icons.cancel,
            clear,
            flat: true,
            tint: ink,
          ),
    suffixIconConstraints: const BoxConstraints(minWidth: 44, maxHeight: 44),
    contentPadding: const EdgeInsetsDirectional.fromSTEB(0, 11, 14, 11),
    border: const OutlineInputBorder(
      borderSide: BorderSide.none,
      borderRadius: BorderRadius.all(Radius.circular(40)),
    ),
  );
}

class FindField extends StatefulWidget {
  const FindField(this.find, this.hint, {super.key});
  final LibraryFind find;
  final String hint;

  @override
  State<FindField> createState() => _FindFieldState();
}

class _FindFieldState extends State<FindField> {
  final _focus = FocusNode(debugLabel: 'Search your library');

  LibraryFind get find => widget.find;

  @override
  void dispose() {
    _focus.dispose();
    super.dispose();
  }

  void _clear() {
    find.clear();
    _focus.requestFocus();
  }

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: UiEdge.page),
    child: GlassSurface(
      child: ListenableBuilder(
        listenable: find.input,
        builder: (context, _) => Semantics(
          container: true,
          label: find.input.text.isEmpty ? null : widget.hint,
          child: TextField(
            controller: find.input,
            focusNode: _focus,
            autocorrect: false,
            keyboardType: TextInputType.text,
            textInputAction: TextInputAction.search,
            inputFormatters: [
              LengthLimitingTextInputFormatter(LibraryFind.longest),
            ],
            style: searchType(context),
            onTapOutside: (_) => _focus.unfocus(),
            onChanged: find.type,
            onSubmitted: (words) => find.type(words, now: true),
            decoration: searchLook(
              context,
              hint: SizedBox(
                height: MediaQuery.textScalerOf(context).scale(_size) * 1.26,
                child: FittedBox(
                  fit: BoxFit.scaleDown,
                  alignment: AlignmentDirectional.centerStart,
                  child: Text(
                    widget.hint,
                    maxLines: 1,
                    softWrap: false,
                    style: searchType(
                      context,
                    ).copyWith(color: Tones.of(context).secondary),
                  ),
                ),
              ),
              clear: find.input.text.isEmpty ? null : _clear,
            ),
          ),
        ),
      ),
    ),
  );
}
