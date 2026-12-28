import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/reader_sheet.dart';
import '../../ui/sheet_pull.dart';
import '../../ui/wp_glyph.dart';
import '../i18n/language.dart';

Future<T?> showChatSheet<T>(
  BuildContext context,
  Worded title,
  Widget Function(ScrollController scroll) content,
) => showReaderSheet<T>(
  context: context,
  backgroundColor: Colors.transparent,
  constraints: const BoxConstraints(maxWidth: 680),
  barrierColor: const Color(0x52000000),
  builder: (c) => _PhoneSheet(title, content),
);

class _PhoneSheet extends StatefulWidget {
  const _PhoneSheet(this.title, this.content);
  final Worded title;
  final Widget Function(ScrollController scroll) content;

  @override
  State<_PhoneSheet> createState() => _SheetState();
}

void showChatDetail(BuildContext context, String label, Widget page) {
  context.findAncestorStateOfType<_SheetState>()!.open(label, page);
}

class _SheetState extends State<_PhoneSheet> {
  ({String label, Widget page})? detail;
  void open(String label, Widget body) {
    FocusScope.of(context).unfocus();
    setState(() => detail = (label: label, page: body));
  }

  void back() => setState(() => detail = null);

  @override
  Widget build(BuildContext context) {
    final keyboard = MediaQuery.viewInsetsOf(context).bottom;
    final large =
        MediaQuery.sizeOf(context).height < 540 ||
        MediaQuery.textScalerOf(context).scale(17) > 22;
    final tone = Tones.of(context);
    return PopScope<Object?>(
      canPop: detail == null,
      onPopInvokedWithResult: (popped, _) {
        if (popped || !mounted || detail == null) return;
        SheetPull.away(context) ? Navigator.pop(context) : back();
      },
      child: Padding(
        padding: EdgeInsets.only(bottom: keyboard),
        child: DraggableScrollableSheet(
          expand: false,
          snap: true,
          snapSizes: large ? null : const [.68],
          minChildSize: large ? .72 : .42,
          initialChildSize: large ? .98 : .68,
          maxChildSize: .98,
          builder: (c, scroll) => SheetFace(
            color: tone.raised,
            shape: const RoundedRectangleBorder(
              borderRadius: BorderRadius.vertical(top: Radius.circular(32)),
            ),
            child: SafeArea(
              top: false,
              bottom: false,
              child: LayoutBuilder(
                builder: (c, box) => Column(
                  children: [
                    const SheetGrip(),
                    if (box.maxHeight > 210)
                      Padding(
                        padding: const EdgeInsets.symmetric(horizontal: 14),
                        child: Row(
                          children: [
                            if (detail == null)
                              const SizedBox(width: 44)
                            else
                              circle(
                                context.words.appBack,
                                Icons.arrow_back_ios_new,
                                back,
                              ),
                            Expanded(
                              child: BarTitle(
                                text(
                                  detail?.label ?? widget.title(context.words),
                                  18,
                                  bold: true,
                                  lines: 2,
                                  align: TextAlign.center,
                                  phone: PhoneText.body,
                                ),
                              ),
                            ),
                            IconButton(
                              tooltip: context.words.commonClose,
                              style: IconButton.styleFrom(
                                backgroundColor: tone.control,
                                visualDensity: VisualDensity.standard,
                                minimumSize: const Size.square(44),
                                tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                              ),
                              onPressed: () => Navigator.pop(context),
                              icon: const WpGlyph(Icons.close, size: 20),
                            ),
                          ],
                        ),
                      ),
                    Expanded(
                      child: Stack(
                        fit: StackFit.expand,
                        children: [
                          ExcludeFocus(
                            excluding: detail != null,
                            child: Offstage(
                              offstage: detail != null,
                              child: widget.content(scroll),
                            ),
                          ),
                          if (detail case final selected?)
                            TweenAnimationBuilder<double>(
                              tween: Tween(begin: .14, end: 0),
                              duration: motion(context, 226),
                              curve: curve,
                              builder: (_, x, child) => FractionalTranslation(
                                translation: Offset(x, 0),
                                child: child,
                              ),
                              child: selected.page,
                            ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
