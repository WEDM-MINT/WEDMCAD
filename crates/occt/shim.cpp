// Cienka warstwa C (extern "C") na systemowym OpenCASCADE 7.6 dla programu BRYLY.
// Zasady: zadny wyjątek C++ nie wychodzi na zewnatrz; kazda funkcja zwraca nullptr / kod bledu,
// a tresc bledu jest w b_blad(). Uchwyt "Obj" = ksztalt + tagi (historia: z jakich cech pochodzi
// kazda sciana i krawedz), dzieki czemu wybor "powstale z cechy X" dziala bez numerow.
#include <BRepPrimAPI_MakePrism.hxx>
#include <BRepPrimAPI_MakeRevol.hxx>
#include <BRepAlgoAPI_Cut.hxx>
#include <BRepAlgoAPI_Fuse.hxx>
#include <BRepAlgoAPI_Common.hxx>
#include <set>
#include <BRepAlgoAPI_Splitter.hxx>
#include <BRepFilletAPI_MakeFillet.hxx>
#include <BRepFilletAPI_MakeChamfer.hxx>
#include <BRepOffsetAPI_MakeThickSolid.hxx>
#include <BRepOffset_MakeOffset.hxx>
#include <BRepOffsetAPI_MakePipeShell.hxx>
#include <BRepOffsetAPI_ThruSections.hxx>
#include <BRepBuilderAPI_MakeEdge.hxx>
#include <BRepBuilderAPI_MakeWire.hxx>
#include <BRepBuilderAPI_MakeFace.hxx>
#include <BRepBuilderAPI_FindPlane.hxx>
#include <BRepBuilderAPI_Transform.hxx>
#include <BRepCheck_Analyzer.hxx>
#include <BRepClass_FaceClassifier.hxx>
#include <GeomAPI_ProjectPointOnSurf.hxx>
#include <BRepGProp.hxx>
#include <GProp_GProps.hxx>
#include <BRepAdaptor_Curve.hxx>
#include <BRepAdaptor_Surface.hxx>
#include <BRepBndLib.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRep_Tool.hxx>
#include <BRep_Builder.hxx>
#include <GC_MakeArcOfCircle.hxx>
#include <GCPnts_TangentialDeflection.hxx>
#include <LocOpe_DPrism.hxx>
#include <Bnd_Box.hxx>
#include <TopExp.hxx>
#include <BRepClass3d_SolidClassifier.hxx>
#include <BRepTools.hxx>
#include <memory>
#include <TopExp_Explorer.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Compound.hxx>
#include <TopTools_IndexedMapOfShape.hxx>
#include <TopTools_IndexedDataMapOfShapeListOfShape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopTools_ListIteratorOfListOfShape.hxx>
#include <STEPControl_Writer.hxx>
#include <STEPControl_Reader.hxx>
#include <StlAPI_Writer.hxx>
#include <StlAPI_Reader.hxx>
#include <BRepBuilderAPI_Sewing.hxx>
#include <BRepBuilderAPI_MakeSolid.hxx>
#include <ShapeFix_Solid.hxx>
#include <sstream>
#include <ShapeUpgrade_UnifySameDomain.hxx>
#include <BRepTools_History.hxx>
#include <Message_ProgressIndicator.hxx>
#include <Message_ProgressRange.hxx>
#include <Message.hxx>
#include <Message_Messenger.hxx>
#include <Message_PrinterOStream.hxx>
#include <Interface_Static.hxx>
#include <unistd.h>
#include <fcntl.h>
#include <iostream>
#include <cstdio>
#include <Standard_Failure.hxx>
#include <Standard_Version.hxx>
#include <Poly_Triangulation.hxx>
#include <gp_Trsf.hxx>
#include <gp_Ax1.hxx>
#include <gp_Ax2.hxx>
#include <gp_Circ.hxx>
#include <gp_Pln.hxx>
#include <cstring>
#include <climits>
#include <cmath>
#include <chrono>
#include <string>
#include <vector>
#include <unordered_map>
#include <functional>
#include <algorithm>

using std::string; using std::vector;

struct SH { size_t operator()(const TopoDS_Shape& s) const { return (size_t)s.HashCode(INT_MAX); } };
struct SE { bool operator()(const TopoDS_Shape& a, const TopoDS_Shape& b) const { return a.IsSame(b); } };
typedef std::unordered_map<TopoDS_Shape, vector<int>, SH, SE> Tags;
// Pamięć wyniku kontroli (#17, 2026-12-10): przebudowa sprawdzała ten sam kształt kilka razy (bryła po cesze, potem jako
// narzędzie albo bryła końcowa) - w obudowie 47 z 205 kontroli było powtórką;
// z pamięcią przebudowa obudowy 3,8 s -> 3,26 s, raport 21 modeli identyczny.
// Wynik zależy tylko od `s`, a `s` w Obj po utworzeniu się nie zmienia, więc wynik pamiętamy w Obj; kopia Obj
// (b_kopia, b_nowe_tagi) dziedziczy go razem z tym samym kształtem. Kto kiedyś podmieni `s` w istniejącym Obj,
// musi wyzerować `kontrola_jest`.
// Mapy ścian i krawędzi liczone raz (#21, 2026-12-15): każde pytanie o jedną ścianę/krawędź (b_krawedzie_sciany,
// b_konce_krawedzi, b_sciana_zawiera, b_tagi) budowało od nowa mapy całej bryły, a `tylko.rs` i reguły wyboru pytają
// w pętli po ścianach - czas rósł z kwadratem liczby ścian. Mapy zależą tylko od `s`, więc jak wynik kontroli (#17)
// pamiętamy je w Obj; liczone przy pierwszym pytaniu (po ustawieniu `s`). Wspólny shared_ptr: kopia Obj z tym samym
// kształtem (b_kopia, b_nowe_tagi) korzysta z tych samych, już gotowych map (po zbudowaniu tylko czytane).
// Numeracja ta sama co wcześniej (ten sam TopExp::MapShapes), więc numery ścian/krawędzi się nie zmieniają.
struct Mapy { TopTools_IndexedMapOfShape f, e; };
// Kto kiedyś podmieni `s` w istniejącym Obj (po pierwszym pytaniu o mapy/kontrolę), musi wyzerować `kontrola_jest` i `mapy`.
struct Obj { TopoDS_Shape s; Tags tags; bool kontrola_jest = false; double kontrola[16] = {0}; mutable std::shared_ptr<const Mapy> mapy; };

static thread_local string g_err;
static thread_local double g_deadline = 0;
static double now_s() { return std::chrono::duration<double>(std::chrono::steady_clock::now().time_since_epoch()).count(); }
static bool przekroczono() { return g_deadline > 0 && now_s() > g_deadline; }

struct Wskaznik : public Message_ProgressIndicator {
  Standard_Boolean UserBreak() override { return przekroczono(); }
  void Show(const Message_ProgressScope&, const Standard_Boolean) override {}
};

struct Blad { string t; Blad(const string& s) : t(s) {} };
#define PROBUJ try {
#define LAP(ret) } catch (Standard_Failure& e) { \
    const char* m = e.GetMessageString(); g_err = string(e.DynamicType()->Name()) + (m && *m ? string(": ") + m : string()); return ret; } \
  catch (Blad& e) { g_err = e.t; return ret; } \
  catch (std::exception& e) { g_err = string("wyjątek C++: ") + e.what(); return ret; } \
  catch (...) { g_err = "nieznany wyjątek C++"; return ret; }

static void dodaj_tag(vector<int>& v, int t) { auto it = std::lower_bound(v.begin(), v.end(), t); if (it == v.end() || *it != t) v.insert(it, t); }
static void dodaj_tagi(vector<int>& v, const vector<int>& w) { for (int t : w) dodaj_tag(v, t); }

static const Mapy& mapy(const Obj* o) {
  if (!o->mapy) { auto m = std::make_shared<Mapy>(); TopExp::MapShapes(o->s, TopAbs_FACE, m->f); TopExp::MapShapes(o->s, TopAbs_EDGE, m->e); o->mapy = m; }
  return *o->mapy;
}
static void bryly_z(const TopoDS_Shape& s, vector<TopoDS_Shape>& out) {
  for (TopExp_Explorer ex(s, TopAbs_SOLID); ex.More(); ex.Next()) out.push_back(ex.Current());
}
static TopoDS_Shape zbierz(const vector<TopoDS_Shape>& v) {
  if (v.size() == 1) return v[0];
  TopoDS_Compound c; BRep_Builder b; b.MakeCompound(c); for (auto& x : v) b.Add(c, x); return c;
}
static double objetosc_zn(const TopoDS_Shape& s) { GProp_GProps p; BRepGProp::VolumeProperties(s, p); return p.Mass(); }
// bryly o ujemnej objetosci (odwrocona orientacja po przeciaganiu) odwracamy
static TopoDS_Shape napraw_orientacje(const TopoDS_Shape& s) {
  vector<TopoDS_Shape> bs; bryly_z(s, bs); if (bs.empty()) return s;
  bool zmiana = false;
  for (auto& b : bs) if (objetosc_zn(b) < 0) { b.Reverse(); zmiana = true; }
  return zmiana ? zbierz(bs) : s;
}
static void uzupelnij_tagi(Obj* o, int fid) {
  const TopTools_IndexedMapOfShape& fm = mapy(o).f; const TopTools_IndexedMapOfShape& em = mapy(o).e;
  for (int i = 1; i <= fm.Extent(); i++) { auto& v = o->tags[fm(i)]; if (v.empty()) v.push_back(fid); }
  for (int i = 1; i <= em.Extent(); i++) { auto& v = o->tags[em(i)]; if (v.empty()) v.push_back(fid); }
}
static Obj* nowy(const TopoDS_Shape& s, int fid) {
  if (s.IsNull()) throw Blad("operacja zwrocila pusty kształt");
  Obj* o = new Obj; o->s = s; uzupelnij_tagi(o, fid); return o;
}

// --- propagacja tagow przez historie operacji ---
struct Hist {
  std::function<const TopTools_ListOfShape&(const TopoDS_Shape&)> mod, gen;
  std::function<bool(const TopoDS_Shape&)> del;
};
static void propaguj(const Hist& h, const vector<const Obj*>& stare, Obj* wyn, int fid, bool dodaj_fid) {
  const TopTools_IndexedMapOfShape& fm = mapy(wyn).f; const TopTools_IndexedMapOfShape& em = mapy(wyn).e;
  auto w_wyniku = [&](const TopoDS_Shape& y) { return y.ShapeType() == TopAbs_FACE ? fm.Contains(y) : (y.ShapeType() == TopAbs_EDGE ? em.Contains(y) : false); };
  for (const Obj* o : stare) {
    const TopTools_IndexedMapOfShape& of = mapy(o).f; const TopTools_IndexedMapOfShape& oe = mapy(o).e;
    for (int pass = 0; pass < 2; pass++) {
      const TopTools_IndexedMapOfShape& M = pass == 0 ? of : oe;
      for (int i = 1; i <= M.Extent(); i++) {
        const TopoDS_Shape& x = M(i);
        static const vector<int> pusty;
        auto it = o->tags.find(x); const vector<int>& tx = it == o->tags.end() ? pusty : it->second;
        if (h.gen) { for (TopTools_ListIteratorOfListOfShape li(h.gen(x)); li.More(); li.Next()) if (w_wyniku(li.Value())) dodaj_tag(wyn->tags[li.Value()], fid); }
        if (h.del && h.del(x)) continue;
        const TopTools_ListOfShape& m = h.mod(x);
        if (!m.IsEmpty()) {
          for (TopTools_ListIteratorOfListOfShape li(m); li.More(); li.Next()) if (w_wyniku(li.Value())) {
            auto& v = wyn->tags[li.Value()]; dodaj_tagi(v, tx); if (dodaj_fid) dodaj_tag(v, fid);
          }
        } else if (w_wyniku(x)) dodaj_tagi(wyn->tags[x], tx);
      }
    }
  }
}
static Hist hist_z(BRepBuilderAPI_MakeShape& ms) {
  Hist h; h.mod = [&ms](const TopoDS_Shape& s) -> const TopTools_ListOfShape& { return ms.Modified(s); };
  h.gen = [&ms](const TopoDS_Shape& s) -> const TopTools_ListOfShape& { return ms.Generated(s); };
  h.del = [&ms](const TopoDS_Shape& s) { return (bool)ms.IsDeleted(s); };
  return h;
}

// OCCT pisze statystyki STEP na stdout - psuje to wyjscie JSON, wiec na czas zapisu/odczytu STEP kierujemy stdout na /dev/null
struct CichyStdout {
  int stary = -1;
  CichyStdout() {
    fflush(stdout); std::cout.flush();
    int nul = open(
#ifdef _WIN32
      "NUL",
#else
      "/dev/null",
#endif
      O_WRONLY);
    if (nul >= 0) { stary = dup(1); dup2(nul, 1); close(nul); }
  }
  ~CichyStdout() { if (stary >= 0) { fflush(stdout); std::cout.flush(); dup2(stary, 1); close(stary); } }
};

extern "C" {
typedef void* H;
const char* b_blad() { return g_err.c_str(); }
const char* b_wersja() { return OCC_VERSION_STRING_EXT; }
void b_limit(double sekundy) { g_deadline = sekundy > 0 ? now_s() + sekundy : 0; }
int b_przekroczono() { return przekroczono() ? 1 : 0; }
void b_zwolnij(H a) { delete (Obj*)a; }
H b_kopia(H a) { return new Obj(*(Obj*)a); }

// ---------- profile: elementy 0=linia(6) 1=luk3(9) 2=okrag(7: srodek, normalna, r) ----------
static TopoDS_Wire zrob_wire(int nel, const int* kinds, const double*& d, bool closed) {
  BRepBuilderAPI_MakeWire mw; gp_Pnt pierwszy, ostatni; bool mam = false;
  for (int i = 0; i < nel; i++) {
    TopoDS_Edge e; gp_Pnt p0, p1;
    if (kinds[i] == 0) {
      p0 = gp_Pnt(d[0], d[1], d[2]); p1 = gp_Pnt(d[3], d[4], d[5]); d += 6;
      if (p0.Distance(p1) < 1e-9) throw Blad("odcinek o zerowej długości w profilu");
      e = BRepBuilderAPI_MakeEdge(p0, p1);
    } else if (kinds[i] == 1) {
      p0 = gp_Pnt(d[0], d[1], d[2]); gp_Pnt pm(d[3], d[4], d[5]); p1 = gp_Pnt(d[6], d[7], d[8]); d += 9;
      GC_MakeArcOfCircle arc(p0, pm, p1);
      if (!arc.IsDone()) throw Blad("łuk przez 3 punkty jest niemozliwy (punkty wspolliniowe lub pokrywajace się)");
      e = BRepBuilderAPI_MakeEdge(arc.Value());
    } else {
      gp_Pnt c(d[0], d[1], d[2]); gp_Dir n(d[3], d[4], d[5]); double r = d[6]; d += 7;
      if (r <= 0) throw Blad("promień okręgu musi być dodatni");
      e = BRepBuilderAPI_MakeEdge(gp_Circ(gp_Ax2(c, n), r)); p0 = p1 = c;
      if (nel != 1) throw Blad("okrąg musi być osobnym elementem szkicu");
    }
    if (e.IsNull()) throw Blad("nie udalo się zbudowac krawędzi profilu");
    if (!mam) { pierwszy = p0; mam = true; }
    ostatni = p1; mw.Add(e);
    if (!mw.IsDone()) throw Blad("elementy profilu nie tworza spojnego lancucha (przerwa lub brak styku konca z poczatkiem)");
  }
  if (closed && nel > 0 && kinds[0] != 2 && pierwszy.Distance(ostatni) > 1e-9) {
    mw.Add(BRepBuilderAPI_MakeEdge(ostatni, pierwszy));
  }
  mw.Build(); if (!mw.IsDone()) throw Blad("nie udalo się zbudowac konturu");
  return mw.Wire();
}

H b_wire(int nel, const int* kinds, const double* data, int closed, int fid) {
  PROBUJ
    const double* d = data; TopoDS_Wire w = zrob_wire(nel, kinds, d, closed != 0);
    return nowy(w, fid);
  LAP(nullptr)
}

// wypelnienie konturu, ktory sam sie przecina (prosba 29.11): plaszczyzna dzielona liniami konturu na obszary,
// zostaja wszystkie obszary zamkniete (bez zewnetrznego), zlaczone w jeden profil
H b_wypelnij(H a, int fid) {
  PROBUJ
    Obj* A = (Obj*)a;
    BRepBuilderAPI_FindPlane fp(A->s, 1e-6);
    if (!fp.Found()) throw Blad("kontur nie leży w jednej płaszczyźnie");
    Bnd_Box bb; BRepBndLib::Add(A->s, bb); double x0, y0, z0, x1, y1, z1; bb.Get(x0, y0, z0, x1, y1, z1);
    double L = 2.0 * std::sqrt((x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0) + (z1 - z0) * (z1 - z0)) + 10.0;
    gp_Pln pl(gp_Pnt((x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2), fp.Plane()->Axis().Direction());
    TopoDS_Face duza = BRepBuilderAPI_MakeFace(pl, -L, L, -L, L);
    // kazda krawedz osobnym narzedziem - OCCT nie przecina ze soba krawedzi jednego narzedzia
    TopTools_ListOfShape la, lt; la.Append(duza);
    for (TopExp_Explorer ex(A->s, TopAbs_EDGE); ex.More(); ex.Next()) lt.Append(ex.Current());
    BRepAlgoAPI_Splitter sp; sp.SetArguments(la); sp.SetTools(lt); sp.Build();
    if (!sp.IsDone() || sp.HasErrors()) throw Blad("podział płaszczyzny konturem nie powiódł się");
    vector<TopoDS_Shape> obszary;
    for (TopExp_Explorer ex(sp.Shape(), TopAbs_FACE); ex.More(); ex.Next()) {
      Bnd_Box b; BRepBndLib::Add(ex.Current(), b); double a0, b0, c0, a1, b1, c1; b.Get(a0, b0, c0, a1, b1, c1);
      double r = std::max({a1 - a0, b1 - b0, c1 - c0});
      if (r > 1.5 * L) continue;  // obszar zewnetrzny (siega brzegu duzej sciany)
      obszary.push_back(ex.Current());
    }
    if (obszary.empty()) throw Blad("kontur nie zamyka żadnego obszaru");
    if (getenv("WEDMCAD_DIAG")) { int n = 0; for (TopExp_Explorer ex(sp.Shape(), TopAbs_FACE); ex.More(); ex.Next()) n++;
      fprintf(stderr, "wypelnij: scian po podziale %d, obszarow %zu\n", n, obszary.size());
      for (auto& o : obszary) { GProp_GProps p; BRepGProp::SurfaceProperties(o, p); fprintf(stderr, "  pole %.2f poprawny %d\n", p.Mass(), (int)BRepCheck_Analyzer(o).IsValid()); } }
    // obszary osobno (stykaja sie tylko w punktach przeciec); bryly po wyciagnieciu laczy przebudowa
    return nowy(zbierz(obszary), fid);
  LAP(nullptr)
}

H b_profil(int nw, const int* nel, const int* closed, const int* kinds, const double* data, int fid) {
  PROBUJ
    const double* d = data; const int* k = kinds;
    vector<TopoDS_Wire> ws; vector<TopoDS_Face> fs; vector<double> pola; vector<Bnd_Box> bb;
    for (int w = 0; w < nw; w++) {
      if (!closed[w]) throw Blad("profil do bryły musi być zamknięty (polilinia: dodaj 'zamknięta')");
      TopoDS_Wire wire = zrob_wire(nel[w], k, d, true); k += nel[w];
      BRepBuilderAPI_MakeFace mf(wire, Standard_True);
      if (!mf.IsDone()) throw Blad("kontur nie jest plaski albo się przecina - nie da się zrobic z niego plaszczyzny");
      ws.push_back(wire); fs.push_back(mf.Face());
      GProp_GProps p; BRepGProp::SurfaceProperties(mf.Face(), p); pola.push_back(std::fabs(p.Mass()));
      Bnd_Box b; BRepBndLib::Add(mf.Face(), b); bb.push_back(b);
    }
    int n = nw; vector<int> ord(n); for (int i = 0; i < n; i++) ord[i] = i;
    std::sort(ord.begin(), ord.end(), [&](int a, int b) { return pola[a] > pola[b]; });
    vector<int> rodzic(n, -1), glebokosc(n, 0);
    for (int ii = 0; ii < n; ii++) {
      int i = ord[ii];
      TopExp_Explorer ev(ws[i], TopAbs_VERTEX); gp_Pnt pt = BRep_Tool::Pnt(TopoDS::Vertex(ev.Current()));
      for (int jj = ii - 1; jj >= 0; jj--) {
        int j = ord[jj];
        if (bb[j].IsOut(pt)) continue;
        BRepClass_FaceClassifier fc(fs[j], pt, 1e-7);
        if (fc.State() == TopAbs_IN) { glebokosc[i] = glebokosc[j] + 1; rodzic[i] = j; break; }  // najblizszy (najmniejszy) obejmujacy
      }
    }
    vector<TopoDS_Shape> wyn; vector<int> idx_wyn(n, -1); vector<double> pole_wyn;
    for (int ii = 0; ii < n; ii++) { int i = ord[ii]; if (glebokosc[i] % 2 == 0) { idx_wyn[i] = (int)wyn.size(); wyn.push_back(fs[i]); pole_wyn.push_back(pola[i]); } }
    // kierunek otworu: dobry, gdy pole sciany zmalalo o pole otworu (tanie; pelna kontrola sciany po kazdym otworze
    // byla kwadratowa wzgledem liczby krawedzi - linie z rysunku z tysiacami punktow liczyly sie minutami)
    auto pole_sc = [](const TopoDS_Face& f) { GProp_GProps p; BRepGProp::SurfaceProperties(f, p); return p.Mass(); };
    for (int ii = 0; ii < n; ii++) {
      int i = ord[ii]; if (glebokosc[i] % 2 == 0) continue;
      int p = rodzic[i]; if (p < 0 || idx_wyn[p] < 0) throw Blad("wewnętrzny błąd układu konturów");
      int k = idx_wyn[p];
      TopoDS_Face f = TopoDS::Face(wyn[k]);
      double oczek = pole_wyn[k] - pola[i];
      BRepBuilderAPI_MakeFace mf(f); mf.Add(TopoDS::Wire(ws[i].Reversed()));
      TopoDS_Face f2 = mf.Face();
      if (std::fabs(pole_sc(f2) - oczek) > 1e-6 * pole_wyn[k] + 1e-9) {
        BRepBuilderAPI_MakeFace mf2(f); mf2.Add(ws[i]); TopoDS_Face f3 = mf2.Face();
        if (std::fabs(pole_sc(f3) - oczek) <= std::fabs(pole_sc(f2) - oczek)) f2 = f3;
      }
      wyn[k] = f2; pole_wyn[k] = oczek;
    }
    return nowy(zbierz(wyn), fid);
  LAP(nullptr)
}

H b_wyciagnij(H a, double dx, double dy, double dz, int fid) {
  PROBUJ
    Obj* o = (Obj*)a; vector<TopoDS_Shape> wyn;
    for (TopExp_Explorer ex(o->s, TopAbs_FACE); ex.More(); ex.Next()) {
      BRepPrimAPI_MakePrism mp(ex.Current(), gp_Vec(dx, dy, dz)); mp.Build();
      if (!mp.IsDone()) throw Blad("wyciągnięcie nie powiodło się");
      wyn.push_back(mp.Shape());
    }
    if (wyn.empty()) throw Blad("brak plaskiego profilu do wyciągnięcia");
    return nowy(napraw_orientacje(zbierz(wyn)), fid);
  LAP(nullptr)
}

// wyciągnięcie z pochyleniem; kierunek wyciagniecia (dx,dy,dz) - dlugosc i zwrot, kat w stopniach (>0 = zwezanie)
H b_wyciagnij_pochylo(H a, double dx, double dy, double dz, double kat_deg, int fid) {
  PROBUJ
    Obj* o = (Obj*)a; vector<TopoDS_Shape> wyn; gp_Vec v(dx, dy, dz); double h = v.Magnitude();
    for (TopExp_Explorer ex(o->s, TopAbs_FACE); ex.More(); ex.Next()) {
      TopoDS_Face f = TopoDS::Face(ex.Current());
      BRepAdaptor_Surface sa(f); if (sa.GetType() != GeomAbs_Plane) throw Blad("pochylenie wymaga plaskiego profilu");
      gp_Pln pl = sa.Plane(); gp_Dir n = pl.Axis().Direction();
      bool odwroc = gp_Vec(n).Dot(v) < 0;
      double ang = kat_deg * M_PI / 180.0; double hh = h / std::cos(ang);
      LocOpe_DPrism dp(f, odwroc ? -hh : hh, odwroc ? -ang : ang);
      TopoDS_Shape r = dp.Shape(); if (r.IsNull()) throw Blad("wyciągnięcie z pochyleniem nie powiodło się");
      wyn.push_back(r);
    }
    if (wyn.empty()) throw Blad("brak plaskiego profilu");
    return nowy(napraw_orientacje(zbierz(wyn)), fid);
  LAP(nullptr)
}

H b_obroc_profil(H a, double px, double py, double pz, double ax, double ay, double az, double kat_deg, int fid) {
  PROBUJ
    Obj* o = (Obj*)a; vector<TopoDS_Shape> wyn; gp_Ax1 os(gp_Pnt(px, py, pz), gp_Dir(ax, ay, az));
    double ang = kat_deg >= 360.0 - 1e-9 ? 2 * M_PI : kat_deg * M_PI / 180.0;
    for (TopExp_Explorer ex(o->s, TopAbs_FACE); ex.More(); ex.Next()) {
      BRepPrimAPI_MakeRevol mr(ex.Current(), os, ang); mr.Build();
      if (!mr.IsDone()) throw Blad("obrót nie powiodło się");
      wyn.push_back(mr.Shape());
    }
    if (wyn.empty()) throw Blad("brak profilu do obrotu");
    return nowy(napraw_orientacje(zbierz(wyn)), fid);
  LAP(nullptr)
}

static TopoDS_Wire zewn_wire(const TopoDS_Shape& s) {
  if (s.ShapeType() == TopAbs_WIRE) return TopoDS::Wire(s);
  for (TopExp_Explorer ex(s, TopAbs_FACE); ex.More(); ex.Next()) {
    TopoDS_Face f = TopoDS::Face(ex.Current()); int n = 0; for (TopExp_Explorer w(f, TopAbs_WIRE); w.More(); w.Next()) n++;
    if (n > 1) throw Blad("profil z otworami nie jest obslugiwany w tej operacji (v0.1)");
    return BRepTools::OuterWire(f);
  }
  for (TopExp_Explorer w(s, TopAbs_WIRE); w.More(); w.Next()) return TopoDS::Wire(w.Current());
  throw Blad("brak konturu");
}

H b_rura(H profil, H sciezka, int fid) {
  PROBUJ
    Obj* p = (Obj*)profil; Obj* sc = (Obj*)sciezka;
    TopoDS_Wire pw = zewn_wire(p->s); TopoDS_Wire spine = zewn_wire(sc->s);
    BRepOffsetAPI_MakePipeShell ps(spine);
    ps.SetTransitionMode(BRepBuilderAPI_RightCorner);
    ps.Add(pw, Standard_False, Standard_False);
    Handle(Wskaznik) ind = new Wskaznik;
    ps.Build(); if (!ps.IsDone()) throw Blad("przeciaganie po sciezce nie powiodło się (profil musi lezec w płaszczyźnie prostopadlej do poczatku ścieżki)");
    if (!ps.MakeSolid()) throw Blad("nie udalo się zamknac bryły po przeciaganiu (czy profil jest zamknięty?)");
    return nowy(napraw_orientacje(ps.Shape()), fid);
  LAP(nullptr)
}

H b_przejscie(int n, H* profile, int gladkie, int fid) {
  PROBUJ
    if (n < 2) throw Blad("przejście wymaga co najmniej dwóch szkiców");
    BRepOffsetAPI_ThruSections ts(Standard_True, gladkie ? Standard_False : Standard_True);
    for (int i = 0; i < n; i++) ts.AddWire(zewn_wire(((Obj*)profile[i])->s));
    ts.Build(); if (!ts.IsDone()) throw Blad("przejście miedzy szkicami nie powiodło się (szkice muszą być zamknięte i podobnie zorientowane)");
    return nowy(napraw_orientacje(ts.Shape()), fid);
  LAP(nullptr)
}

// Scalanie ścian (#13, 2026-12-07): ShapeUpgrade_UnifySameDomain w OCCT 7.6.3 zapętla się (IntUnifyFaces) przy łączeniu
// dwóch ścian jednego walca o PRZECIWNYCH kierunkach osi - np. zaokrąglony narożnik płyty (oś +Z) i ten sam narożnik
// doklejony wyciągnięciem górnej ściany (oś -Z). Limit czasu tego nie przerywa, więc krawędzi między takimi ścianami
// nie scalamy: zostaje kreska na zaokrągleniu, ale przebudowa trwa ułamek sekundy zamiast zawieszenia.
static void nie_scalaj_przeciwnych_walcow(const TopoDS_Shape& s, TopTools_MapOfShape& zostaw) {
  TopTools_IndexedDataMapOfShapeListOfShape m; TopExp::MapShapesAndAncestors(s, TopAbs_EDGE, TopAbs_FACE, m);
  for (int i = 1; i <= m.Extent(); i++) {
    if (m(i).Extent() != 2) continue;
    BRepAdaptor_Surface a(TopoDS::Face(m(i).First()), Standard_False), b(TopoDS::Face(m(i).Last()), Standard_False);
    if (a.GetType() != GeomAbs_Cylinder || b.GetType() != GeomAbs_Cylinder) continue;
    if (a.Cylinder().Axis().Direction().Dot(b.Cylinder().Axis().Direction()) < 0) zostaw.Add(m.FindKey(i));
  }
}

// ---------- boole: op 0 suma, 1 roznica, 2 wspolna; narzedzia naraz jedna lista ----------
H b_boole(int op, H a, int nt, H* t, int fid, int scal) {
  PROBUJ
    Obj* A = (Obj*)a; vector<const Obj*> stare{A};
    TopTools_ListOfShape la, lt; vector<TopoDS_Shape> bs;
    bryly_z(A->s, bs); for (auto& x : bs) la.Append(x);
    for (int i = 0; i < nt; i++) { Obj* T = (Obj*)t[i]; stare.push_back(T); vector<TopoDS_Shape> ts; bryly_z(T->s, ts); for (auto& x : ts) lt.Append(x); }
    if (la.IsEmpty()) throw Blad("pierwszy argument operacji logicznej nie zawiera bryły");
    if (lt.IsEmpty()) throw Blad("narzędzie operacji logicznej nie zawiera bryły");
    BRepAlgoAPI_BooleanOperation* bo; BRepAlgoAPI_Fuse f; BRepAlgoAPI_Cut c; BRepAlgoAPI_Common m;
    bo = op == 0 ? (BRepAlgoAPI_BooleanOperation*)&f : (op == 1 ? (BRepAlgoAPI_BooleanOperation*)&c : (BRepAlgoAPI_BooleanOperation*)&m);
    bo->SetArguments(la); bo->SetTools(lt); bo->SetRunParallel(Standard_True); bo->SetNonDestructive(Standard_True);
    Handle(Wskaznik) ind = new Wskaznik;
    bo->Build(ind->Start());
    if (przekroczono()) throw Blad("PRZEKROCZONY LIMIT CZASU operacji logicznej - przerwano");
    if (!bo->IsDone() || bo->HasErrors()) throw Blad("operacja logiczna (suma/różnica/część wspólna) nie powiodla się - błędy algorytmu");
    TopoDS_Shape r = bo->Shape(); if (r.IsNull()) throw Blad("operacja logiczna dala pusty wynik");
    Obj* o = new Obj; o->s = r;
    try { propaguj(hist_z(*bo), stare, o, fid, true); } catch (...) {}
    if (scal && op == 0) {
      try {
        ShapeUpgrade_UnifySameDomain u(r, Standard_True, Standard_True, Standard_False);
        TopTools_MapOfShape zostaw; nie_scalaj_przeciwnych_walcow(r, zostaw); if (!zostaw.IsEmpty()) u.KeepShapes(zostaw);
        u.Build();
        Obj* o2 = new Obj; o2->s = u.Shape(); Hist h; Handle(BRepTools_History) hh = u.History();
        h.mod = [hh](const TopoDS_Shape& s) -> const TopTools_ListOfShape& { return hh->Modified(s); };
        h.del = [hh](const TopoDS_Shape& s) { return (bool)hh->IsRemoved(s); };
        propaguj(h, vector<const Obj*>{o}, o2, fid, false);
        delete o; o = o2;
      } catch (...) {}
    }
    uzupelnij_tagi(o, fid);
    return o;
  LAP(nullptr)
}

// ---------- zaokraglenie / fazowanie / skorupa ----------
// krawedzie, na ktore OCCT rozciagnie zaokraglenie wskazanych (lancuchy krawedzi stycznych); zwraca liczbe
int b_lancuch(H a, int n, const int* idx, int* out, int cap) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& fm = mapy(A).f; const TopTools_IndexedMapOfShape& em = mapy(A).e;
    BRepFilletAPI_MakeFillet mf(A->s);
    for (int i = 0; i < n; i++) { if (idx[i] < 1 || idx[i] > em.Extent()) throw Blad("wewnętrzny błąd: numer krawędzi poza zakresem"); mf.Add(1.0, TopoDS::Edge(em(idx[i]))); }
    int k = 0;
    for (int c = 1; c <= mf.NbContours(); c++)
      for (int e = 1; e <= mf.NbEdges(c); e++) { int j = em.FindIndex(mf.Edge(c, e)); if (j > 0) { if (k < cap) out[k] = j; k++; } }
    return k; // liczba wszystkich - gdy wieksza od cap, wolajacy ponawia z wiekszym buforem
  LAP(-1)
}
// usuniecie krawedzi miedzy scianami na jednej powierzchni (prosba 29.11): n = 0 - cala bryla, inaczej tylko wskazane
H b_ujednolic(H a, int n, const int* idx, int fid) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& fm = mapy(A).f; const TopTools_IndexedMapOfShape& em = mapy(A).e;
    ShapeUpgrade_UnifySameDomain u(A->s, Standard_True, Standard_True, Standard_False);
    TopTools_MapOfShape zostaw; nie_scalaj_przeciwnych_walcow(A->s, zostaw);
    if (n > 0) {
      std::set<int> wsk(idx, idx + n);
      for (int i = 1; i <= em.Extent(); i++) if (!wsk.count(i)) zostaw.Add(em(i));
    }
    if (!zostaw.IsEmpty()) u.KeepShapes(zostaw);
    u.Build();
    Obj* o = new Obj; o->s = u.Shape();
    try {
      Hist h; Handle(BRepTools_History) hh = u.History();
      h.mod = [hh](const TopoDS_Shape& s) -> const TopTools_ListOfShape& { return hh->Modified(s); };
      h.del = [hh](const TopoDS_Shape& s) { return (bool)hh->IsRemoved(s); };
      propaguj(h, vector<const Obj*>{A}, o, fid, false);
    } catch (...) {}
    uzupelnij_tagi(o, fid);
    return o;
  LAP(nullptr)
}
H b_zaokraglij(H a, int n, const int* idx, double r, int faz, int fid) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& fm = mapy(A).f; const TopTools_IndexedMapOfShape& em = mapy(A).e;
    Handle(Wskaznik) ind = new Wskaznik;
    BRepBuilderAPI_MakeShape* ms = nullptr; BRepFilletAPI_MakeFillet* mf = nullptr; BRepFilletAPI_MakeChamfer* mc = nullptr;
    if (faz) { mc = new BRepFilletAPI_MakeChamfer(A->s); ms = mc; } else { mf = new BRepFilletAPI_MakeFillet(A->s); ms = mf; }
    std::unique_ptr<BRepBuilderAPI_MakeShape> guard(ms);
    for (int i = 0; i < n; i++) {
      if (idx[i] < 1 || idx[i] > em.Extent()) throw Blad("wewnętrzny błąd: numer krawędzi poza zakresem");
      TopoDS_Edge e = TopoDS::Edge(em(idx[i]));
      if (faz) mc->Add(r, e); else mf->Add(r, e);
    }
    ms->Build();
    if (przekroczono()) throw Blad("PRZEKROCZONY LIMIT CZASU");
    if (!ms->IsDone()) throw Blad(faz ? "fazowanie nie powiodło się" : "zaokrąglenie nie powiodło się");
    Obj* o = new Obj; o->s = ms->Shape();
    try { propaguj(hist_z(*ms), vector<const Obj*>{A}, o, fid, true); } catch (...) {}
    uzupelnij_tagi(o, fid);
    return o;
  LAP(nullptr)
}

H b_skorupa(H a, int nf, const int* idx, double grub, int fid) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& fm = mapy(A).f; const TopTools_IndexedMapOfShape& em = mapy(A).e;
    TopTools_ListOfShape rm;
    for (int i = 0; i < nf; i++) { if (idx[i] < 1 || idx[i] > fm.Extent()) throw Blad("numer ściany poza zakresem"); rm.Append(fm(idx[i])); }
    BRepOffsetAPI_MakeThickSolid th;
    th.MakeThickSolidByJoin(A->s, rm, grub, 1e-4, BRepOffset_Skin, Standard_False, Standard_False, GeomAbs_Intersection);
    th.Build(); if (!th.IsDone()) throw Blad("skorupa nie powiodła się (zbyt gruba ścianka lub zbyt mały promień zaokrągleń względem grubości)");
    Obj* o = new Obj; o->s = th.Shape();
    try { propaguj(hist_z(th), vector<const Obj*>{A}, o, fid, true); } catch (...) {}
    uzupelnij_tagi(o, fid);
    return o;
  LAP(nullptr)
}

// ---------- przeksztalcenia ----------
static void przenies_tagi(BRepBuilderAPI_Transform& tr, const Obj* A, Obj* o) {
  const TopTools_IndexedMapOfShape& fm = mapy(A).f; const TopTools_IndexedMapOfShape& em = mapy(A).e;
  for (int pass = 0; pass < 2; pass++) {
    const TopTools_IndexedMapOfShape& M = pass == 0 ? fm : em;
    for (int i = 1; i <= M.Extent(); i++) {
      auto it = A->tags.find(M(i)); if (it == A->tags.end()) continue;
      TopoDS_Shape y = tr.ModifiedShape(M(i)); if (y.IsNull()) continue;
      dodaj_tagi(o->tags[y], it->second);
    }
  }
}
// macierz 3x4 wierszami (obrot+przesuniecie); kopia zawsze
H b_transf(H a, const double* m, int fid) {
  PROBUJ
    Obj* A = (Obj*)a; gp_Trsf t; t.SetValues(m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], m[9], m[10], m[11]);
    BRepBuilderAPI_Transform tr(A->s, t, Standard_True); if (!tr.IsDone()) throw Blad("przekształcenie nie powiodło się");
    Obj* o = new Obj; o->s = tr.Shape(); przenies_tagi(tr, A, o); uzupelnij_tagi(o, fid); return o;
  LAP(nullptr)
}
H b_lustro(H a, double px, double py, double pz, double nx, double ny, double nz, int fid) {
  PROBUJ
    Obj* A = (Obj*)a; gp_Trsf t; t.SetMirror(gp_Ax2(gp_Pnt(px, py, pz), gp_Dir(nx, ny, nz)));
    BRepBuilderAPI_Transform tr(A->s, t, Standard_True); if (!tr.IsDone()) throw Blad("lustro nie powiodło się");
    Obj* o = new Obj; o->s = napraw_orientacje(tr.Shape()); przenies_tagi(tr, A, o); uzupelnij_tagi(o, fid); return o;
  LAP(nullptr)
}
// szyk: n kopii wg macierzy 3x4 (n*12 liczb); wynik = compound
H b_szyk(H a, int n, const double* mats, int fid) {
  PROBUJ
    Obj* A = (Obj*)a; Obj* o = new Obj; std::unique_ptr<Obj> g(o);
    TopoDS_Compound c; BRep_Builder b; b.MakeCompound(c);
    for (int i = 0; i < n; i++) {
      const double* m = mats + 12 * i; gp_Trsf t; t.SetValues(m[0], m[1], m[2], m[3], m[4], m[5], m[6], m[7], m[8], m[9], m[10], m[11]);
      BRepBuilderAPI_Transform tr(A->s, t, Standard_True); if (!tr.IsDone()) throw Blad("szyk: przekształcenie nie powiodło się");
      TopoDS_Shape s = tr.Shape();
      vector<TopoDS_Shape> bs; bryly_z(s, bs); for (auto& x : bs) b.Add(c, x);
      przenies_tagi(tr, A, o);
    }
    o->s = c; uzupelnij_tagi(o, fid); g.release(); return o;
  LAP(nullptr)
}
// odcisniecie: linie (druty) lezace na scianach dziela te sciany (jak "imprint" w Plasticity); wynik - same bryly
H b_odcisnij(H a, int nt, H* t, int fid) {
  PROBUJ
    Obj* A = (Obj*)a; TopTools_ListOfShape la, lt; la.Append(A->s);
    for (int i = 0; i < nt; i++) lt.Append(((Obj*)t[i])->s);
    BRepAlgoAPI_Splitter sp; sp.SetArguments(la); sp.SetTools(lt); sp.SetRunParallel(Standard_True); sp.SetNonDestructive(Standard_True);
    sp.Build();
    if (!sp.IsDone() || sp.HasErrors()) throw Blad("odciśnięcie szkicu nie powiodło się - błędy algorytmu");
    vector<TopoDS_Shape> bs; bryly_z(sp.Shape(), bs);
    if (bs.empty()) throw Blad("odciśnięcie szkicu dało pusty wynik");
    Obj* o = new Obj; o->s = zbierz(bs);
    try { propaguj(hist_z(sp), vector<const Obj*>{A}, o, fid, true); } catch (...) {}
    uzupelnij_tagi(o, fid);
    return o;
  LAP(nullptr)
}
H b_zloz(int n, H* t, int fid) {
  PROBUJ
    TopoDS_Compound c; BRep_Builder b; b.MakeCompound(c); Obj* o = new Obj; std::unique_ptr<Obj> g(o);
    for (int i = 0; i < n; i++) { Obj* x = (Obj*)t[i]; vector<TopoDS_Shape> bs; bryly_z(x->s, bs); for (auto& y : bs) b.Add(c, y); for (auto& kv : x->tags) dodaj_tagi(o->tags[kv.first], kv.second); }
    o->s = c; uzupelnij_tagi(o, fid); g.release(); return o;
  LAP(nullptr)
}
H b_nowe_tagi(H a, int fid) {
  PROBUJ
    Obj* A = (Obj*)a; Obj* o = new Obj; o->s = A->s; o->mapy = A->mapy; o->kontrola_jest = A->kontrola_jest;
    std::memcpy(o->kontrola, A->kontrola, sizeof o->kontrola); uzupelnij_tagi(o, fid); return o;
  LAP(nullptr)
}

// ---------- kontrola i informacje ----------
// wyjscie[0..]: valid, nbryl, powloki_zamkniete(1/0), objetosc, pole, cx,cy,cz, xmin,ymin,zmin,xmax,ymax,zmax, nscian, nkrawedzi
int b_kontrola(H a, double* w) {
  PROBUJ
    Obj* A = (Obj*)a; const TopoDS_Shape& s = A->s;
    if (A->kontrola_jest) { std::memcpy(w, A->kontrola, sizeof A->kontrola); return 1; }
    for (int i = 0; i < 16; i++) w[i] = 0;
    if (s.IsNull()) return 0;
    w[0] = BRepCheck_Analyzer(s, Standard_True, Standard_True).IsValid() ? 1 : 0;
    vector<TopoDS_Shape> bs; bryly_z(s, bs); w[1] = (double)bs.size();
    bool zam = !bs.empty();
    for (auto& b : bs) for (TopExp_Explorer ex(b, TopAbs_SHELL); ex.More(); ex.Next()) if (!BRep_Tool::IsClosed(ex.Current())) zam = false;
    w[2] = zam ? 1 : 0;
    if (!bs.empty()) {
      GProp_GProps p; BRepGProp::VolumeProperties(s, p); w[3] = p.Mass(); gp_Pnt c = p.CentreOfMass(); w[5] = c.X(); w[6] = c.Y(); w[7] = c.Z();
      GProp_GProps q; BRepGProp::SurfaceProperties(s, q); w[4] = q.Mass();
      Bnd_Box bx; BRepBndLib::AddOptimal(s, bx, Standard_False, Standard_False);
      if (!bx.IsVoid()) bx.Get(w[8], w[9], w[10], w[11], w[12], w[13]);
    }
    w[14] = mapy(A).f.Extent(); w[15] = mapy(A).e.Extent();
    std::memcpy(A->kontrola, w, sizeof A->kontrola); A->kontrola_jest = true;
    return 1;
  LAP(0)
}

int b_ile(H a, int rodzaj) {  // 0 krawedzie 1 sciany
  Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& m = rodzaj == 0 ? mapy(A).e : mapy(A).f; return m.Extent();
}
static void bbox_do(const TopoDS_Shape& s, double* o) {
  Bnd_Box b; BRepBndLib::AddOptimal(s, b, Standard_False, Standard_False);
  if (b.IsVoid()) { for (int i = 0; i < 6; i++) o[i] = 0; return; }
  b.Get(o[0], o[1], o[2], o[3], o[4], o[5]);
}
// krawedzie: krok 16: typ(0 linia,1 okrag pelny,2 luk,3 inny), bbox6, cx,cy,cz, dx,dy,dz, r, dlugosc, 0
int b_krawedzie(H a, double* out) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& em = mapy(A).e;
    for (int i = 1; i <= em.Extent(); i++) {
      double* o = out + 16 * (i - 1); for (int k = 0; k < 16; k++) o[k] = 0;
      TopoDS_Edge e = TopoDS::Edge(em(i));
      if (BRep_Tool::Degenerated(e)) { o[0] = 3; continue; }
      BRepAdaptor_Curve c(e); bbox_do(e, o + 1);
      double f = c.FirstParameter(), l = c.LastParameter(); gp_Pnt pm = c.Value(0.5 * (f + l));
      o[7] = pm.X(); o[8] = pm.Y(); o[9] = pm.Z();
      GProp_GProps lp; BRepGProp::LinearProperties(e, lp); o[14] = lp.Mass();
      if (c.GetType() == GeomAbs_Line) { o[0] = 0; gp_Pnt p0 = c.Value(f), p1 = c.Value(l); gp_Vec v(p0, p1); if (v.Magnitude() > 0) v.Normalize(); o[10] = v.X(); o[11] = v.Y(); o[12] = v.Z(); }
      else if (c.GetType() == GeomAbs_Circle) {
        gp_Circ ci = c.Circle(); o[0] = (std::fabs((l - f) - 2 * M_PI) < 1e-7) ? 1 : 2;
        o[7] = ci.Location().X(); o[8] = ci.Location().Y(); o[9] = ci.Location().Z();
        gp_Dir n = ci.Axis().Direction(); o[10] = n.X(); o[11] = n.Y(); o[12] = n.Z(); o[13] = ci.Radius();
      } else o[0] = 3;
    }
    return 1;
  LAP(0)
}
// sciany: krok 16: typ(0 plaszczyzna,1 walec,2 stozek,3 kula,4 torus,5 inna), bbox6, cx,cy,cz(srodek masy), nx,ny,nz (zewn. normalna / os), r, pole, 0
int b_sciany(H a, double* out) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& fm = mapy(A).f;
    for (int i = 1; i <= fm.Extent(); i++) {
      double* o = out + 16 * (i - 1); for (int k = 0; k < 16; k++) o[k] = 0;
      TopoDS_Face f = TopoDS::Face(fm(i)); BRepAdaptor_Surface s(f); bbox_do(f, o + 1);
      GProp_GProps p; BRepGProp::SurfaceProperties(f, p); gp_Pnt c = p.CentreOfMass(); o[7] = c.X(); o[8] = c.Y(); o[9] = c.Z(); o[14] = p.Mass();
      switch (s.GetType()) {
        case GeomAbs_Plane: { o[0] = 0; gp_Dir n = s.Plane().Axis().Direction(); if (f.Orientation() == TopAbs_REVERSED) n.Reverse(); o[10] = n.X(); o[11] = n.Y(); o[12] = n.Z(); break; }
        case GeomAbs_Cylinder: { o[0] = 1; gp_Dir n = s.Cylinder().Axis().Direction(); o[10] = n.X(); o[11] = n.Y(); o[12] = n.Z(); o[13] = s.Cylinder().Radius(); break; }
        case GeomAbs_Cone: { o[0] = 2; gp_Dir n = s.Cone().Axis().Direction(); o[10] = n.X(); o[11] = n.Y(); o[12] = n.Z(); break; }
        case GeomAbs_Sphere: o[0] = 3; o[13] = s.Sphere().Radius(); break;
        case GeomAbs_Torus: o[0] = 4; break;
        default: o[0] = 5;
      }
    }
    return 1;
  LAP(0)
}
int b_krawedzie_sciany(H a, int idx, int* out, int cap) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& fm = mapy(A).f; const TopTools_IndexedMapOfShape& em = mapy(A).e;
    if (idx < 1 || idx > fm.Extent()) return -1;
    TopTools_IndexedMapOfShape lm; TopExp::MapShapes(fm(idx), TopAbs_EDGE, lm);
    int n = 0; for (int i = 1; i <= lm.Extent(); i++) { int k = em.FindIndex(lm(i)); if (k > 0) { if (n < cap) out[n] = k; n++; } }
    return n; // jak b_lancuch: liczba wszystkich
  LAP(-1)
}
// jedna sciana (numer 1.. jak w b_sciany) jako osobny ksztalt - np. do wyciagniecia sciany
// konce krawedzi idx (1..): out[0..3] poczatek, out[3..6] koniec; 0 - brak
int b_konce_krawedzi(H a, int idx, double* out) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& fm = mapy(A).f; const TopTools_IndexedMapOfShape& em = mapy(A).e;
    if (idx < 1 || idx > em.Extent()) return 0;
    TopoDS_Vertex v1, v2; TopExp::Vertices(TopoDS::Edge(em(idx)), v1, v2, Standard_True);
    if (v1.IsNull() || v2.IsNull()) return 0;
    gp_Pnt p = BRep_Tool::Pnt(v1), q = BRep_Tool::Pnt(v2);
    out[0] = p.X(); out[1] = p.Y(); out[2] = p.Z(); out[3] = q.X(); out[4] = q.Y(); out[5] = q.Z();
    BRepAdaptor_Curve cu(TopoDS::Edge(em(idx))); gp_Pnt m = cu.Value(0.5 * (cu.FirstParameter() + cu.LastParameter()));
    out[6] = m.X(); out[7] = m.Y(); out[8] = m.Z();
    return 1;
  LAP(0)
}
// punkt wewnatrz bryly (nie na brzegu)
int b_w_bryle(H a, double x, double y, double z) {
  PROBUJ
    BRepClass3d_SolidClassifier sc(((Obj*)a)->s, gp_Pnt(x, y, z), 1e-7);
    return sc.State() == TopAbs_IN ? 1 : 0;
  LAP(0)
}
// czy punkt lezy na scianie idx (1..): blisko jej powierzchni i wewnatrz jej brzegu (regula `zawiera`)
int b_sciana_zawiera(H a, int idx, double x, double y, double z) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& fm = mapy(A).f; const TopTools_IndexedMapOfShape& em = mapy(A).e;
    if (idx < 1 || idx > fm.Extent()) return 0;
    TopoDS_Face f = TopoDS::Face(fm(idx)); gp_Pnt p(x, y, z);
    GeomAPI_ProjectPointOnSurf pr(p, BRep_Tool::Surface(f));
    if (pr.NbPoints() == 0 || pr.LowerDistance() > 1e-3) return 0;
    BRepClass_FaceClassifier fc(f, pr.NearestPoint(), 1e-6);
    return (fc.State() == TopAbs_IN || fc.State() == TopAbs_ON) ? 1 : 0;
  LAP(0)
}
H b_sciana(H a, int idx, int fid) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& fm = mapy(A).f;
    if (idx < 1 || idx > fm.Extent()) throw Blad("nie ma ściany o tym numerze");
    return nowy(fm(idx), fid);
  LAP(nullptr)
}
// sciana idx (1..) pogrubiona wzdluz swojej normalnej o d (d>0 na zewnatrz bryly, d<0 do srodka) - bryla miedzy
// sciana a jej odsunieciem, np. pierscien przy scianie walca (odsuwanie scian zakrzywionych)
H b_pogrub_sciane(H a, int idx, double d, int fid) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& fm = mapy(A).f;
    if (idx < 1 || idx > fm.Extent()) throw Blad("nie ma ściany o tym numerze");
    TopoDS_Shape f = fm(idx); if (d < 0) { f = f.Reversed(); d = -d; }
    BRepOffset_MakeOffset mo; mo.Initialize(f, d, 1e-6, BRepOffset_Skin, Standard_False, Standard_False, GeomAbs_Intersection, Standard_True);
    mo.MakeOffsetShape();
    if (!mo.IsDone()) throw Blad("odsunięcie ściany nie powiodło się (za duża odległość względem promienia?)");
    TopoDS_Shape s = mo.Shape(); TopExp_Explorer ex(s, TopAbs_SOLID);
    if (!ex.More()) throw Blad("odsunięcie ściany nie dało bryły");
    if (!BRepCheck_Analyzer(s).IsValid()) throw Blad("odsunięcie ściany dało uszkodzoną bryłę");
    return nowy(napraw_orientacje(s), fid);
  LAP(nullptr)
}
// tagi: rodzaj 0 krawedz 1 sciana
int b_tagi(H a, int rodzaj, int idx, int* out, int cap) {
  PROBUJ
    Obj* A = (Obj*)a; const TopTools_IndexedMapOfShape& m = rodzaj == 0 ? mapy(A).e : mapy(A).f;
    if (idx < 1 || idx > m.Extent()) return 0;
    auto it = A->tags.find(m(idx)); if (it == A->tags.end()) return 0;
    int n = 0; for (int t : it->second) { if (n < cap) out[n] = t; n++; } return n; // liczba wszystkich
  LAP(0)
}

// ---------- siatka ----------
// tf: numer sciany (1..) kazdego trojkata, ei: numer krawedzi (1..) kazdej polilinii - jak w b_sciany/b_krawedzie
struct Siatka { vector<float> v, nr; vector<unsigned> t; vector<float> ep; vector<unsigned> es; vector<unsigned> tf, ei; };
H b_siatka(H a, double lin, double kat) {
  PROBUJ
    Obj* A = (Obj*)a; BRepMesh_IncrementalMesh mesh(A->s, lin, Standard_False, kat, Standard_True);
    Siatka* S = new Siatka; std::unique_ptr<Siatka> g(S);
    const TopTools_IndexedMapOfShape& fm = mapy(A).f; const TopTools_IndexedMapOfShape& em = mapy(A).e;
    for (int i = 1; i <= fm.Extent(); i++) {
      TopoDS_Face f = TopoDS::Face(fm(i)); TopLoc_Location loc; Handle(Poly_Triangulation) tr = BRep_Tool::Triangulation(f, loc);
      if (tr.IsNull()) continue;
      gp_Trsf T = loc.Transformation(); bool rev = f.Orientation() == TopAbs_REVERSED; unsigned base = (unsigned)(S->v.size() / 3);
      int nn = tr->NbNodes(); vector<double> nrm(3 * nn, 0.0);
      for (int k = 1; k <= nn; k++) { gp_Pnt p = tr->Node(k).Transformed(T); S->v.push_back((float)p.X()); S->v.push_back((float)p.Y()); S->v.push_back((float)p.Z()); }
      for (int k = 1; k <= tr->NbTriangles(); k++) {
        int a1, a2, a3; tr->Triangle(k).Get(a1, a2, a3); if (rev) std::swap(a2, a3);
        S->t.push_back(base + a1 - 1); S->t.push_back(base + a2 - 1); S->t.push_back(base + a3 - 1); S->tf.push_back((unsigned)i);
        gp_Pnt p1 = tr->Node(a1).Transformed(T), p2 = tr->Node(a2).Transformed(T), p3 = tr->Node(a3).Transformed(T);
        gp_Vec n = gp_Vec(p1, p2).Crossed(gp_Vec(p1, p3));
        for (int q : {a1, a2, a3}) { nrm[3 * (q - 1)] += n.X(); nrm[3 * (q - 1) + 1] += n.Y(); nrm[3 * (q - 1) + 2] += n.Z(); }
      }
      for (int k = 0; k < nn; k++) {
        double x = nrm[3 * k], y = nrm[3 * k + 1], z = nrm[3 * k + 2], l = std::sqrt(x * x + y * y + z * z); if (l > 0) { x /= l; y /= l; z /= l; }
        S->nr.push_back((float)x); S->nr.push_back((float)y); S->nr.push_back((float)z);
      }
    }
    for (int i = 1; i <= em.Extent(); i++) {
      TopoDS_Edge e = TopoDS::Edge(em(i)); if (BRep_Tool::Degenerated(e)) continue;
      BRepAdaptor_Curve c(e); GCPnts_TangentialDeflection td(c, kat, lin);
      S->es.push_back((unsigned)(S->ep.size() / 3)); S->ei.push_back((unsigned)i);
      for (int k = 1; k <= td.NbPoints(); k++) { gp_Pnt p = td.Value(k); S->ep.push_back((float)p.X()); S->ep.push_back((float)p.Y()); S->ep.push_back((float)p.Z()); }
    }
    S->es.push_back((unsigned)(S->ep.size() / 3));
    g.release(); return S;
  LAP(nullptr)
}
void b_siatka_rozmiary(H s, unsigned* nv, unsigned* nt, unsigned* nep, unsigned* nes) {
  Siatka* S = (Siatka*)s; *nv = S->v.size() / 3; *nt = S->t.size() / 3; *nep = S->ep.size() / 3; *nes = S->es.size();
}
void b_siatka_dane(H s, float* v, float* nr, unsigned* t, float* ep, unsigned* es) {
  Siatka* S = (Siatka*)s;
  memcpy(v, S->v.data(), S->v.size() * 4); memcpy(nr, S->nr.data(), S->nr.size() * 4); memcpy(t, S->t.data(), S->t.size() * 4);
  memcpy(ep, S->ep.data(), S->ep.size() * 4); memcpy(es, S->es.data(), S->es.size() * 4);
}
void b_siatka_indeksy(H s, unsigned* tf, unsigned* ei) {
  Siatka* S = (Siatka*)s; memcpy(tf, S->tf.data(), S->tf.size() * 4); memcpy(ei, S->ei.data(), S->ei.size() * 4);
}
void b_siatka_zwolnij(H s) { delete (Siatka*)s; }

// ---------- pliki ----------
int b_step_zapisz(H a, const char* sciezka) {
  PROBUJ
    CichyStdout cicho;
    STEPControl_Writer w; if (w.Transfer(((Obj*)a)->s, STEPControl_AsIs) != IFSelect_RetDone) throw Blad("zapis STEP: błąd przekazania kształtu");
    if (w.Write(sciezka) != IFSelect_RetDone) throw Blad(string("zapis STEP: nie można zapisać pliku ") + sciezka);
    return 1;
  LAP(0)
}
H b_step_czytaj(const char* sciezka, int fid) {
  PROBUJ
    CichyStdout cicho;
    STEPControl_Reader r; IFSelect_ReturnStatus st = r.ReadFile(sciezka);
    if (st != IFSelect_RetDone) throw Blad(string("odczyt STEP: nie można wczytac pliku ") + sciezka);
    if (r.TransferRoots() <= 0) throw Blad("odczyt STEP: plik nie zawiera brył");
    TopoDS_Shape s = r.OneShape(); if (s.IsNull()) throw Blad("odczyt STEP: pusty wynik");
    vector<TopoDS_Shape> bs; bryly_z(s, bs); if (bs.empty()) throw Blad("odczyt STEP: plik nie zawiera brył (same powierzchnie?)");
    return nowy(zbierz(bs), fid);
  LAP(nullptr)
}
// bryla OCCT z tekstu .brep (np. migawka bryly z pliku .fmk Foremki)
H b_brep_z_tekstu(const char* buf, size_t n, int fid) {
  PROBUJ
    std::istringstream in(string(buf, n)); TopoDS_Shape s; BRep_Builder b;
    BRepTools::Read(s, in, b);
    if (s.IsNull()) throw Blad("odczyt BREP: pusty albo uszkodzony zapis");
    vector<TopoDS_Shape> bs; bryly_z(s, bs); if (bs.empty()) throw Blad("odczyt BREP: zapis nie zawiera brył");
    return nowy(napraw_orientacje(zbierz(bs)), fid);
  LAP(nullptr)
}
// STL -> bryla: trojkaty zszyte w powloke i zamkniete w bryle (kazdy trojkat = sciana)
H b_stl_czytaj(const char* sciezka, int fid) {
  PROBUJ
    CichyStdout cicho;
    TopoDS_Shape s; StlAPI_Reader r; if (!r.Read(s, sciezka)) throw Blad(string("odczyt STL: nie można wczytać pliku ") + sciezka);
    BRepBuilderAPI_Sewing sz(1e-4); sz.Add(s); sz.Perform(); TopoDS_Shape zs = sz.SewedShape();
    vector<TopoDS_Shape> wyn;
    for (TopExp_Explorer ex(zs, TopAbs_SHELL); ex.More(); ex.Next()) {
      BRepBuilderAPI_MakeSolid ms(TopoDS::Shell(ex.Current())); if (!ms.IsDone()) continue;
      ShapeFix_Solid fx(ms.Solid()); fx.Perform(); wyn.push_back(fx.Solid());
    }
    if (wyn.empty()) throw Blad("odczyt STL: siatka nie jest zamknięta - nie da się zrobić bryły");
    return nowy(napraw_orientacje(zbierz(wyn)), fid);
  LAP(nullptr)
}
int b_stl_zapisz(H a, const char* sciezka, double lin, double kat) {
  PROBUJ
    // stara (np. grubsza) siatka nie moze zostac - siatka do druku zawsze od nowa
    Obj* A = (Obj*)a; BRepTools::Clean(A->s); BRepMesh_IncrementalMesh mesh(A->s, lin, Standard_False, kat, Standard_True);
    StlAPI_Writer w; w.ASCIIMode() = Standard_False;
    if (!w.Write(A->s, sciezka)) throw Blad(string("zapis STL nie powiodło się: ") + sciezka);
    return 1;
  LAP(0)
}
}
