import 'package:flutter/widgets.dart';

class ClosesWithLanguage extends StatefulWidget {
  const ClosesWithLanguage(this.child, {super.key});
  final Widget child;

  @override
  State<ClosesWithLanguage> createState() => _ClosesWithLanguageState();
}

class _ClosesWithLanguageState extends State<ClosesWithLanguage> {
  Locale? _opened;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final now = Localizations.localeOf(context);
    if (_opened != null && _opened != now) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _close());
    }
    _opened = now;
  }

  void _close() {
    if (!mounted) return;
    final route = ModalRoute.of(context);
    if (route != null && route.isActive) {
      Navigator.of(context).removeRoute(route);
    }
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
