import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../data/diagnostics/reports.dart';
import '../../ui/adaptive.dart';
import '../i18n/language.dart';

class DevelopmentMark extends StatelessWidget {
  const DevelopmentMark(this.api, {required this.child, super.key});
  final Api api;
  final Widget child;

  static const _pages = {'reader', 'tv_reader'};

  @override
  Widget build(BuildContext context) {
    final reports = DeviceReports.of(api);
    if (reports == null || !displayOf(context).mobile) return child;
    final top = MediaQuery.viewPaddingOf(context).top;
    return Stack(
      fit: StackFit.expand,
      children: [
        child,
        ListenableBuilder(
          listenable: Listenable.merge([reports.development, reports.screen]),
          builder: (context, _) =>
              !reports.development.value ||
                  _pages.contains(reports.screen.value)
              ? const SizedBox.shrink()
              : Align(
                  alignment: Alignment.topCenter,
                  child: Padding(
                    padding: EdgeInsets.only(top: top > 12 ? top - 9 : 2),
                    child: const _Mark(),
                  ),
                ),
        ),
      ],
    );
  }
}

class _Mark extends StatelessWidget {
  const _Mark();

  @override
  Widget build(BuildContext context) => Semantics(
    container: true,
    label: context.words.diagnosticsOn,
    child: const IgnorePointer(
      child: SizedBox(
        width: 20,
        height: 5,
        child: DecoratedBox(
          decoration: ShapeDecoration(
            color: Color(0xff9b50ed),
            shape: StadiumBorder(),
          ),
        ),
      ),
    ),
  );
}
