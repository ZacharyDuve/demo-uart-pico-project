// Self made example of blinking with a task

#![no_std]
#![no_main]

use cortex_m::prelude::{_embedded_hal_serial_Read};
use embassy_executor::Spawner;
use embassy_rp::{Peri, gpio::{AnyPin, Level, Output}, uart};
use embassy_time::Timer;
use embassy_sync::{blocking_mutex, channel};
use {defmt_rtt as _, panic_probe as _};

enum LEDState {
    Off,
    On
}



#[embassy_executor::main]
async fn main(spawner: Spawner) {

    // Need to declaire as static to ensure that we can use
    static COMMAND_CHAN: channel::Channel<blocking_mutex::raw::CriticalSectionRawMutex, LEDState, 1> = channel::Channel::new();

    let p = embassy_rp::init(Default::default());

    spawner.spawn(blink_onboard_led(p.PIN_25.into(), COMMAND_CHAN.receiver()).expect("failed to spawn blink onboard led"));
    

    let uart_config = uart::Config::default();
    // Debug print the uart baudrate to keep me from losing my mind
    defmt::debug!("Uart configuration of buadrate: {:?}", uart_config.baudrate);
    let uart_conn = uart::Uart::new_blocking(p.UART0, p.PIN_0, p.PIN_1, uart_config);

    spawner.spawn(uart_handle_commands(uart_conn, COMMAND_CHAN.sender()).expect("error spawning echo uart task"));

}

#[embassy_executor::task]
async fn blink_onboard_led(pin: Peri<'static, AnyPin>, receiver: channel::Receiver<'static, blocking_mutex::raw::CriticalSectionRawMutex, LEDState, 1>) {
    let mut led = Output::new(pin, Level::Low);
    // loop {
    //     led.set_high();
    //     Timer::after_millis(150).await;
    //     led.set_low();
    //     Timer::after_millis(300).await;
    // }

    loop {
        let command = receiver.receive().await;

        match command {
            LEDState::Off => led.set_low(),
            LEDState::On => led.set_high(),
        }
    }
}

#[embassy_executor::task]
async fn uart_handle_commands(mut uart_conn: uart::Uart<'static, uart::Blocking>, sender: channel::Sender<'static, blocking_mutex::raw::CriticalSectionRawMutex, LEDState, 1>) {
    
    let on_text= "On\r\n".as_bytes();
    let off_text = "Off\r\n".as_bytes();
    let unknown_command_text = "Unknown command\r\n".as_bytes();

    loop {
        let r_result = uart_conn.read();
        
        match r_result {
            Err(_e) => {
                // Instead of erroring lets wait until command start
                Timer::after_millis(1).await;
            },
            Ok(word) => {
                match word {
                    0x30 => {
                        // 0x30 in ASCII is '0'
                        sender.send(LEDState::Off).await;
                        uart_conn.blocking_write(off_text).unwrap();
                    },
                    0x31 => {
                        // 0x31 in ASCII is '1'
                        sender.send(LEDState::On).await;
                        uart_conn.blocking_write(on_text).unwrap();
                    }
                    _ => {
                        uart_conn.blocking_write(unknown_command_text).unwrap();
                    }
                }
            }
        }
    }
}
