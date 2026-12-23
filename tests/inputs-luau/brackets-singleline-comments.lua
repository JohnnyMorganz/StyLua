type Foo = {
	[string -- after key
	]: number,
}

type Bar = {
	[ -- before key
	string]: number,
}

local x = foo<<string -- after type
>>(1)

local y = foo<< -- before types
string, number>>(1)
