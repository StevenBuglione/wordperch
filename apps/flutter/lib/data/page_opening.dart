abstract interface class PageOpening {
  double get clock;
  Future<void> get gone;
  bool get plain;
  void warmed(String step, int milliseconds);
  Future<void> finish({required bool whole});
}
