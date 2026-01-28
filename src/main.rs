#![allow(unused)]

mod jsonslimmer;

fn main()
{
	let obj = json::parse(
		&std::fs::read_to_string("save.json").unwrap()
	).unwrap();

	let d1 = jsonslimmer::Dictonary::init(&obj);
	let ir = d1.quick_send(obj);

	let bin = d1.to_raw();
	let d2 = jsonslimmer::Dictonary::from_raw(bin);

	let out = d2.quick_recv(ir);

	println!("{out:#}");
}