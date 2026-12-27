// Ders Dağılım — OR-Tools CP-SAT köprüsü
//
// Modelin tamamı Rust tarafında kurulur ve protobuf (CpModelProto) olarak
// buraya gönderilir. Bu dosya yalnızca üç işi yapar:
//   1. Modeli ve parametreleri çözer (parse),
//   2. Rust'taki AtomicBool'u izler ve true olunca aramayı durdurur,
//   3. Bulunan her yeni çözümü serileştirip Rust geri çağrısına iletir.
//
// C ABI kullanıldığı için Rust tarafında ek bir bağ (binding) üreticisine
// gerek yoktur.

#include <atomic>
#include <cstdlib>
#include <cstring>
#include <exception>
#include <chrono>
#include <string>
#include <thread>

#include "ortools/sat/cp_model.pb.h"
#include "ortools/sat/sat_parameters.pb.h"
#include "ortools/sat/swig_helper.h"

namespace sat = operations_research::sat;

extern "C" {
// Her yeni (daha iyi) çözümde çağrılır. `veri` serileştirilmiş CpSolverResponse'tur
// ve yalnızca çağrı süresince geçerlidir.
typedef void (*dd_cozum_geri_cagrisi)(void* kullanici, const unsigned char* veri, size_t uzunluk);
}

namespace {

class CozumBildirici : public sat::SolutionCallback {
 public:
  CozumBildirici(dd_cozum_geri_cagrisi geri_cagri, void* kullanici)
      : geri_cagri_(geri_cagri), kullanici_(kullanici) {}

  void OnSolutionCallback() const override {
    if (geri_cagri_ == nullptr) return;
    std::string seri;
    Response().SerializeToString(&seri);
    geri_cagri_(kullanici_, reinterpret_cast<const unsigned char*>(seri.data()), seri.size());
  }

 private:
  dd_cozum_geri_cagrisi geri_cagri_;
  void* kullanici_;
};

unsigned char* kopyala(const std::string& veri, size_t* uzunluk) {
  *uzunluk = veri.size();
  auto* tampon = static_cast<unsigned char*>(std::malloc(veri.size() > 0 ? veri.size() : 1));
  if (tampon != nullptr && !veri.empty()) {
    std::memcpy(tampon, veri.data(), veri.size());
  }
  return tampon;
}

}  // namespace

extern "C" {

// Modeli çözer. Dönen tampon serileştirilmiş CpSolverResponse'tur ve
// dd_cpsat_birak ile serbest bırakılmalıdır. Hata durumunda nullptr döner.
//
// `durdur` Rust'taki AtomicBool'un adresidir (std::atomic<bool> ile aynı
// bellek düzenine sahiptir; yalnızca okunur). true yapıldığında arama en kısa
// sürede durur ve o ana kadarki en iyi çözüm döndürülür.
unsigned char* dd_cpsat_coz(const unsigned char* model_tampon, size_t model_uzunluk,
                            const unsigned char* param_tampon, size_t param_uzunluk,
                            bool* durdur, dd_cozum_geri_cagrisi geri_cagri,
                            void* kullanici, size_t* cikti_uzunluk) {
  *cikti_uzunluk = 0;
  try {
    sat::CpModelProto model;
    if (!model.ParseFromArray(model_tampon, static_cast<int>(model_uzunluk))) {
      return nullptr;
    }
    sat::SatParameters parametreler;
    if (param_uzunluk > 0 &&
        !parametreler.ParseFromArray(param_tampon, static_cast<int>(param_uzunluk))) {
      return nullptr;
    }

    // sat::Model'in şablon işlevleri (GetOrCreate vb.) burada kullanılmamalıdır:
    // nesneleri, Windows'ta her DLL'de farklı olan bir statik adresle bulurlar ve
    // buradan verilen durdurma bayrağı çözücüye hiç ulaşmaz. SolveWrapper'ın
    // tüm kodu OR-Tools kitaplığının içindedir.
    sat::SolveWrapper cozucu;
    cozucu.SetParameters(parametreler);
    CozumBildirici bildirici(geri_cagri, kullanici);
    cozucu.AddSolutionCallback(bildirici);

    // Kullanıcının bayrağını izleyip aramayı durduran küçük gözcü.
    std::atomic<bool> bitti(false);
    auto* kullanici_bayragi = reinterpret_cast<std::atomic<bool>*>(durdur);
    std::thread gozcu([&]() {
      while (!bitti.load()) {
        if (kullanici_bayragi != nullptr && kullanici_bayragi->load()) {
          cozucu.StopSearch();
          return;
        }
        std::this_thread::sleep_for(std::chrono::milliseconds(50));
      }
    });
    struct Bitir {
      std::atomic<bool>& bitti;
      std::thread& gozcu;
      ~Bitir() {
        bitti.store(true);
        if (gozcu.joinable()) gozcu.join();
      }
    } bitir{bitti, gozcu};

    const sat::CpSolverResponse yanit = cozucu.Solve(model);
    std::string seri;
    yanit.SerializeToString(&seri);
    return kopyala(seri, cikti_uzunluk);
  } catch (const std::exception&) {
    return nullptr;
  } catch (...) {
    return nullptr;
  }
}

void dd_cpsat_birak(unsigned char* tampon) { std::free(tampon); }

}  // extern "C"
