import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/faded_glass.dart';
import '../ui/hint_ink.dart';
import '../ui/wp_glyph.dart';
import 'i18n/language.dart';

class PhoneCollectionFilter extends StatelessWidget {
  const PhoneCollectionFilter(
    this.filter,
    this.focus,
    this.refresh, {
    super.key,
  });

  final TextEditingController filter;
  final FocusNode focus;
  final VoidCallback refresh;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final solid = AccessScope.opaque(context) || tones == Tones.contrast;
    return Padding(
      padding: const EdgeInsets.fromLTRB(20, 0, 20, 14),
      child: TextField(
        controller: filter,
        focusNode: focus,
        textInputAction: TextInputAction.search,
        autocorrect: false,
        style: type(17, color: tones.ink, tracking: -.32, optical: true),
        onChanged: (_) => refresh(),
        onTapOutside: (_) => focus.unfocus(),
        decoration: InputDecoration(
          prefixIcon: WpGlyph(
            Icons.search,
            size: 21,
            color: tones.coverCaption,
          ),
          prefixIconConstraints: const BoxConstraints(
            minHeight: 44,
            minWidth: 44,
          ),
          hintText: context.words.clientFindATitle,
          hintStyle: type(17, color: hintInk(context), tracking: -.32),
          isDense: true,
          contentPadding: const EdgeInsetsDirectional.fromSTEB(0, 10, 16, 10),
          filled: true,
          fillColor: solid ? tones.raised : tones.ink.withValues(alpha: .105),
          border: const OutlineInputBorder(
            borderSide: BorderSide.none,
            borderRadius: BorderRadius.all(Radius.circular(30)),
          ),
          suffixIcon: filter.text.isEmpty
              ? null
              : circle(context.words.notesClearSearch, Icons.cancel, () {
                  filter.clear();
                  refresh();
                }, flat: true),
        ),
      ),
    );
  }
}

class ReturnToFilter extends StatelessWidget {
  const ReturnToFilter(this.scroll, this.focus, {super.key});

  final ScrollController scroll;
  final FocusNode focus;

  @override
  Widget build(BuildContext context) {
    final duration = motion(context, 300);
    Future<void> reveal() async {
      if (!scroll.hasClients) return;
      if (duration == Duration.zero) {
        scroll.jumpTo(0);
      } else {
        await scroll.animateTo(
          0,
          duration: duration,
          curve: Curves.easeOutCubic,
        );
      }
      await WidgetsBinding.instance.endOfFrame;
      if (context.mounted &&
          ModalRoute.isCurrentOf(context) == true &&
          scroll.hasClients &&
          scroll.offset <= 1) {
        focus.requestFocus();
      }
    }

    return SizedBox(
      width: 76,
      child: ListenableBuilder(
        listenable: scroll,
        child: Center(
          child: GlassSurface(
            overArtwork: true,
            child: circle(
              context.words.clientFindATitle,
              Icons.search,
              reveal,
              flat: true,
            ),
          ),
        ),
        builder: (_, child) {
          final visible = scroll.hasClients && scroll.offset > 200;
          return ExcludeFocus(
            excluding: !visible,
            child: IgnorePointer(
              ignoring: !visible,
              child: FadedGlass.towards(
                visible ? 1 : 0,
                duration: motion(context, 160),
                child: child!,
              ),
            ),
          );
        },
      ),
    );
  }
}
