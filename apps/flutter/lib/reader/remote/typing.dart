import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../data/remote.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';
import 'desk.dart';

class TypeOnTv extends StatefulWidget {
  const TypeOnTv(this.desk, this.field, {super.key});
  final RemoteDesk desk;
  final RemoteTyping field;
  @override
  State<TypeOnTv> createState() => _TypeOnTvState();
}

class _TypeOnTvState extends State<TypeOnTv> {
  late final field = TextEditingController(text: widget.field.text);
  DateTime? _typedAt;

  @override
  void didUpdateWidget(TypeOnTv oldWidget) {
    super.didUpdateWidget(oldWidget);
    final typed = _typedAt;
    final quiet =
        typed == null ||
        DateTime.now().difference(typed) > const Duration(seconds: 2);
    if (quiet && widget.field.text != field.text) {
      field.value = TextEditingValue(
        text: widget.field.text,
        selection: TextSelection.collapsed(offset: widget.field.text.length),
      );
    }
  }

  @override
  void dispose() {
    field.dispose();
    super.dispose();
  }

  void _changed(String text) {
    _typedAt = DateTime.now();
    widget.desk.type(text);
  }

  @override
  Widget build(BuildContext context) {
    final w = context.words, tones = Tones.of(context);
    final label = widget.field.label.trim();
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 4),
          child: Text(
            w.remoteTypeOnTv,
            style: type(22, weight: FontWeight.w700, color: tones.ink),
          ),
        ),
        const SizedBox(height: 12),
        DecoratedBox(
          decoration: pane(
            fill: tones.surface(context),
            radius: UiCorner.group,
          ),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.end,
            children: [
              Expanded(
                child: TextField(
                  key: const ValueKey('remote.typing'),
                  controller: field,
                  autofocus: true,
                  minLines: 1,
                  maxLines: 5,
                  maxLength: 2000,
                  buildCounter:
                      (
                        _, {
                        required currentLength,
                        required isFocused,
                        maxLength,
                      }) => null,
                  textInputAction: TextInputAction.done,
                  style: type(17, color: tones.ink),
                  decoration: InputDecoration(
                    hintText: label.isEmpty ? w.remoteTypeHere : label,
                    filled: false,
                    border: InputBorder.none,
                    contentPadding: const EdgeInsets.fromLTRB(18, 15, 4, 15),
                  ),
                  onChanged: _changed,
                  onEditingComplete: () => unawaited(widget.desk.submit()),
                ),
              ),
              ListenableBuilder(
                listenable: field,
                builder: (context, _) => field.text.isEmpty
                    ? const SizedBox(width: 14)
                    : Press(
                        w.librarySearchClear,
                        () {
                          field.clear();
                          _changed('');
                        },
                        SizedBox.square(
                          dimension: 50,
                          child: Center(
                            child: WpGlyph(
                              Icons.cancel,
                              size: 20,
                              color: tones.secondary,
                            ),
                          ),
                        ),
                        feel: true,
                      ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
