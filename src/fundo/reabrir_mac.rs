//! Com o segundo plano aberto, clicar no app não cria outro processo: o macOS só manda
//! um pedido de "reabrir" para o que já existe. Aqui ele vira o pedido de abrir a janela.

use objc2::{
    AllocAnyThread, DefinedClass, define_class, msg_send, rc::Retained, runtime::NSObject, sel,
};
use objc2_foundation::{NSAppleEventDescriptor, NSAppleEventManager};

const CLASSE: u32 = u32::from_be_bytes(*b"aevt");
const REABRIR: u32 = u32::from_be_bytes(*b"rapp");

define_class!(
    // SAFETY: NSObject não impõe nada a quem herda dele, e `Reabrir` não implementa `Drop`.
    #[unsafe(super(NSObject))]
    #[ivars = Box<dyn Fn()>]
    pub struct Reabrir;

    impl Reabrir {
        // SAFETY: a assinatura é a que o NSAppleEventManager espera.
        #[unsafe(method(reabrir:resposta:))]
        fn reabrir(&self, _evento: &NSAppleEventDescriptor, _resposta: &NSAppleEventDescriptor) {
            (self.ivars())();
        }
    }
);

impl Reabrir {
    pub fn novo(acao: impl Fn() + 'static) -> Retained<Self> {
        let objeto = Self::alloc().set_ivars(Box::new(acao));
        // SAFETY: `init` do NSObject, com a assinatura certa.
        unsafe { msg_send![super(objeto), init] }
    }

    /// Precisa vir depois de o app iniciar, porque o próprio AppKit registra o dele.
    pub fn registrar(&self) {
        // SAFETY: o seletor existe acima, e quem chama guarda `self` até o fim do laço.
        unsafe {
            NSAppleEventManager::sharedAppleEventManager()
                .setEventHandler_andSelector_forEventClass_andEventID(
                    self,
                    sel!(reabrir:resposta:),
                    CLASSE,
                    REABRIR,
                );
        }
    }
}
